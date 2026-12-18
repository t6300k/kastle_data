# KASTLE Global Dataset Portal - Catalog Validation Script
# Validates data/categories.json and data/datasets.json against portal rules.

$ErrorActionPreference = "Stop"

$categoriesPath = Join-Path $PSScriptRoot "..\data\categories.json"
$datasetsPath = Join-Path $PSScriptRoot "..\data\datasets.json"

$categories = Get-Content -Path $categoriesPath -Raw -Encoding UTF8 | ConvertFrom-Json
$datasets = Get-Content -Path $datasetsPath -Raw -Encoding UTF8 | ConvertFrom-Json

$validCategories = @($categories | ForEach-Object { $_.id })
$requiredLangs = @("en", "ko", "zh-cn", "zh-tw", "ja")
$seenIds = @{}
$errors = New-Object System.Collections.Generic.List[string]
$warnings = New-Object System.Collections.Generic.List[string]
$publishedCount = 0
$draftCount = 0

foreach ($item in $datasets) {
    $id = $item.id
    if ([string]::IsNullOrWhiteSpace($id)) {
        $errors.Add("Entry missing required 'id' field.")
        continue
    }
    if ($seenIds.ContainsKey($id)) {
        $errors.Add("${id}: duplicate id detected.")
    } else {
        $seenIds[$id] = $true
    }

    if ([string]::IsNullOrWhiteSpace($item.slug)) {
        $errors.Add("${id}: missing required 'slug' field.")
    }
    if ($validCategories -notcontains $item.category) {
        $errors.Add("${id}: unsupported category '$($item.category)'.")
    }
    if ($item.programs) {
        foreach ($prog in $item.programs) {
            if ($validCategories -notcontains $prog) {
                $errors.Add("${id}: unsupported program '$prog' in programs array.")
            }
        }
    } else {
        $warnings.Add("${id}: missing 'programs' array (will fall back to single category).")
    }
    if ($item.updatedAt -and ($item.updatedAt -notmatch '^\d{4}-\d{2}-\d{2}$')) {
        $errors.Add("${id}: invalid updatedAt format '$($item.updatedAt)' (expected YYYY-MM-DD).")
    }

    foreach ($lang in $requiredLangs) {
        $tr = $item.translations.$lang
        if (-not $tr -or [string]::IsNullOrWhiteSpace($tr.title) -or [string]::IsNullOrWhiteSpace($tr.description)) {
            if ($lang -eq "en") {
                $errors.Add("${id}: missing required English title or description.")
            } else {
                $warnings.Add("${id}: missing translation for '${lang}'.")
            }
        }
    }

    if (-not $item.files -or $item.files.Count -eq 0) {
        $warnings.Add("${id}: empty files array.")
    } else {
        foreach ($f in $item.files) {
            if ($f.url -and ($f.url -notmatch '^https://')) {
                $errors.Add("${id}: invalid non-HTTPS URL '$($f.url)' in file '$($f.name)'.")
            } elseif ([string]::IsNullOrWhiteSpace($f.url)) {
                $warnings.Add("${id}: file '$($f.name)' has empty URL (will display preparing notice).")
            }
        }
    }

    if ($item.status -eq "published") {
        $publishedCount++
    } else {
        $draftCount++
    }
}

Write-Host "Categories: $($validCategories.Count)"
Write-Host "Datasets Total: $($datasets.Count) (Published: $publishedCount, Non-published/Draft: $draftCount)"
Write-Host "Errors: $($errors.Count), Warnings: $($warnings.Count)"

foreach ($w in $warnings) {
    Write-Host "  [WARN] $w"
}
foreach ($e in $errors) {
    Write-Host "  [ERROR] $e"
}

if ($errors.Count -gt 0) {
    exit 1
}
Write-Host "CATALOG VALIDATION PASSED"
