# KASTLE Global Dataset Portal - Large File Split & Release Packaging Script
# Splits files exceeding 2 GiB into <= 1.9 GB binary parts and generates:
# - <BaseName>.part01, <BaseName>.part02, ...
# - SHA256SUMS.txt
# - RESTORE-WINDOWS.bat
# - README.txt

param(
    [Parameter(Mandatory = $true)]
    [string]$InputFile,

    [Parameter(Mandatory = $true)]
    [string]$OutputDir,

    [string]$BaseName = "",

    # Default: 1,900,000,000 bytes (~1.77 GiB, safely below GitHub Releases 2 GiB limit)
    [long]$ChunkSizeBytes = 1900000000
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path -LiteralPath $InputFile)) {
    Write-Error "Input file not found: $InputFile"
    exit 1
}

$resolvedInput = (Resolve-Path -LiteralPath $InputFile).Path
$fileInfo = Get-Item -LiteralPath $resolvedInput
$originalFileName = $fileInfo.Name

if ([string]::IsNullOrWhiteSpace($BaseName)) {
    $BaseName = [System.IO.Path]::GetFileNameWithoutExtension($originalFileName)
}

if (-not (Test-Path -LiteralPath $OutputDir)) {
    New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
}
$resolvedOutput = (Resolve-Path -LiteralPath $OutputDir).Path

Write-Host "Computing original SHA-256 for $originalFileName ($($fileInfo.Length) bytes)..."
$origHash = (Get-FileHash -LiteralPath $resolvedInput -Algorithm SHA256).Hash.ToLower()

$partNames = New-Object System.Collections.Generic.List[string]
$shaLines = New-Object System.Collections.Generic.List[string]
$shaLines.Add("$origHash  $originalFileName")

if ($fileInfo.Length -le $ChunkSizeBytes) {
    $destPath = Join-Path $resolvedOutput $originalFileName
    Copy-Item -LiteralPath $resolvedInput -Destination $destPath -Force
    Write-Host "File is within single-file limit; copied directly to $destPath"
} else {
    $bufferSize = 4MB
    $buffer = New-Object byte[] $bufferSize
    $inStream = [System.IO.File]::OpenRead($resolvedInput)
    try {
        $partIndex = 1
        while ($inStream.Position -lt $inStream.Length) {
            $partName = "{0}.part{1:D2}" -f $BaseName, $partIndex
            $partPath = Join-Path $resolvedOutput $partName
            $partNames.Add($partName)

            $outStream = [System.IO.File]::Create($partPath)
            try {
                [long]$written = 0
                while ($written -lt $ChunkSizeBytes) {
                    $toRead = [int][Math]::Min($bufferSize, $ChunkSizeBytes - $written)
                    $read = $inStream.Read($buffer, 0, $toRead)
                    if ($read -le 0) { break }
                    $outStream.Write($buffer, 0, $read)
                    $written += $read
                }
            } finally {
                $outStream.Close()
            }

            $partHash = (Get-FileHash -LiteralPath $partPath -Algorithm SHA256).Hash.ToLower()
            $shaLines.Add("$partHash  $partName")
            $partSize = (Get-Item -LiteralPath $partPath).Length
            Write-Host "Created $partName ($partSize bytes) SHA256=$partHash"
            $partIndex++
        }
    } finally {
        $inStream.Close()
    }

    # Generate RESTORE-WINDOWS.bat matching exact binary-split part names
    $joinExpr = $partNames -join "+"
    $batLines = @(
        "@echo off",
        "setlocal",
        "echo Restoring $originalFileName from $($partNames.Count) binary-split parts...",
        "copy /b $joinExpr `"$originalFileName`"",
        "if errorlevel 1 (",
        "  echo [ERROR] Failed to merge split parts. Make sure all part files are in this folder.",
        "  exit /b 1",
        ")",
        "echo.",
        "echo Restore complete: $originalFileName",
        "echo Verifying SHA-256 (expected: $origHash):",
        "certutil -hashfile `"$originalFileName`" SHA256",
        "endlocal"
    )
    $batPath = Join-Path $resolvedOutput "RESTORE-WINDOWS.bat"
    [System.IO.File]::WriteAllLines($batPath, $batLines, (New-Object System.Text.UTF8Encoding($false)))

    # Generate README.txt
    $readmeLines = @(
        "KASTLE Global Dataset Portal - Split Archive Restoration Guide",
        "==============================================================",
        "Original File: $originalFileName",
        "Original Size: $($fileInfo.Length) bytes",
        "Original SHA-256: $origHash",
        "Split Method: Sequential binary split ($($partNames.Count) parts)",
        "",
        "[Windows]",
        "Double-click RESTORE-WINDOWS.bat, or run in Command Prompt:",
        "  copy /b $joinExpr `"$originalFileName`"",
        "Verify checksum:",
        "  certutil -hashfile `"$originalFileName`" SHA256",
        "",
        "[macOS / Linux]",
        "Run in Terminal inside the folder containing all part files:",
        "  cat $BaseName.part* > `"$originalFileName`"",
        "Verify checksum:",
        "  shasum -a 256 `"$originalFileName`"   (macOS)",
        "  sha256sum `"$originalFileName`"       (Linux)"
    )
    $readmePath = Join-Path $resolvedOutput "README.txt"
    [System.IO.File]::WriteAllLines($readmePath, $readmeLines, (New-Object System.Text.UTF8Encoding($false)))
}

$sumsPath = Join-Path $resolvedOutput "SHA256SUMS.txt"
[System.IO.File]::WriteAllLines($sumsPath, $shaLines, (New-Object System.Text.UTF8Encoding($false)))
Write-Host "Release packaging complete in: $resolvedOutput"
Write-Host "Original SHA-256: $origHash"
