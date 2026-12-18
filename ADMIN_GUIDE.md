# KASTLE Global Dataset Portal 관리자 운영 매뉴얼
이 문서는 별도의 개발 도구나 관리자 웹페이지 없이, **GitHub 웹 브라우저 화면만으로** 데이터셋을 업로드·수정·게시·비공개 전환하는 방법을 단계별로 안내합니다.

## 파일 보안 및 공개 범위 (업로드 전 필수 확인)
GitHub Releases에 업로드한 파일은 전 세계 누구나 다운로드할 수 있는 공개 파일입니다. 업로드 전 아래 항목을 반드시 확인하세요.
- 개인정보(이름, 주민등록번호, 연락처, 환자 식별정보 등), 비공개 의료정보, 영업비밀이 포함된 파일은 절대 업로드하지 않습니다.
- 원본 데이터셋의 공개 권한과 라이선스(예: CC BY 4.0, MIT, 공공누리 등)를 확인한 뒤 공개가 허용된 파일만 게시합니다.
- 업로드 전 백신 검사 등 악성 파일 여부와 파일 무결성을 확인합니다.
- Repository 쓰기 권한은 필요한 관리자에게만 부여합니다.
- **주의**: 실제 데이터셋 파일은 절대로 Repository 코드 폴더에 직접 올리지 말고, 반드시 **GitHub Releases**에만 업로드합니다.

## 버전 규칙
새 데이터셋을 올리거나 기존 파일을 수정할 때는 아래 형식의 태그를 사용합니다.
- 형식: `<데이터셋-영문ID>-v<주버전>.<부버전>.<수정버전>`
- 예시: `metal-surface-classification-v1.0.0`, `metal-surface-classification-v1.1.0`, `chest-xray-v2.0.0`
- 기존 파일을 덮어쓰기보다 새 버전 Release를 생성하고, 이전 버전 Release는 교육 재현성과 호환성을 위해 가능한 한 유지합니다.

## 단계별 데이터셋 등록 및 운영 절차 (1~16단계)

### 1단계. GitHub Repository 접속
웹 브라우저에서 KASTLE Global Dataset Portal GitHub Repository 페이지에 로그인해 접속합니다.

### 2단계. Releases 메뉴 이동
Repository 메인 화면 오른쪽 사이드바에 있는 **Releases** 링크를 클릭합니다. (처음 생성하는 경우 `Create a new release` 버튼을 클릭합니다.)

### 3단계. 새 Release 생성
Releases 화면 오른쪽 상단의 **Draft a new release** 버튼을 클릭합니다.

### 4단계. 버전 태그 입력 규칙
**Choose a tag** 입력란을 클릭하고 버전 규칙에 맞는 새 태그를 입력한 뒤 `Create new tag: ... on publish`를 선택합니다.
- 예시: `metal-surface-classification-v1.0.0`
- 파일명과 태그는 URL 깨짐 방지를 위해 영문 소문자, 숫자, 하이픈(`-`)만 사용합니다.

### 5단계. Release 제목과 설명 작성
- **Release title**: 데이터셋 이름과 버전을 알아보기 쉽게 입력합니다. (예: `Metal Surface Classification Dataset v1.0.0`)
- **Describe this release**: 데이터셋 구성, 파일 크기, SHA-256 체크섬, 라이선스 및 출처 요약, 분할 파일인 경우 복원 방법을 간략히 적습니다.

### 6단계. 파일 업로드
화면 하단의 **Attach binaries by dropping them here or selecting them** 영역에 데이터셋 파일을 드래그 앤 드롭하거나 클릭해 첨부합니다.
- GitHub Releases는 **파일 1개당 2 GiB 미만** 제한이 있습니다.
- 2 GB를 초과하는 파일은 그대로 올리지 말고 반드시 아래 **7단계**에 따라 분할한 뒤 조각 파일들을 모두 첨부합니다.

### 7단계. 2GB 초과 파일 분할 (1.9 GB 이하 조각 생성)
예시인 `chest_xray.zip`(3.64 GB)처럼 2 GB를 초과하는 원본 파일은 Windows PowerShell에서 프로젝트 내 `scripts/prepare-release.ps1` 스크립트를 실행해 안전하게 분할합니다.
```powershell
powershell -ExecutionPolicy Bypass -File scripts/prepare-release.ps1 `
  -InputFile "dataset\흉부 엑스레이\chest_xray.zip" `
  -OutputDir "release-staging\chest-xray-v1.0.0" `
  -BaseName "chest-xray"
```
실행이 완료되면 `release-staging\chest-xray-v1.0.0\` 폴더에 아래 파일이 자동 생성됩니다.
- `chest-xray.part01`, `chest-xray.part02` (1.9 GB 이하 단순 바이너리 분할 조각)
- `SHA256SUMS.txt` (원본 및 각 조각의 SHA-256 체크섬 목록)
- `RESTORE-WINDOWS.bat` (Windows 사용자 원클릭 복원 배치 파일)
- `README.txt` (Windows / macOS / Linux 복원 및 체크섬 검증 안내)
생성된 이 파일들을 모두 6단계의 Release 첨부 영역에 업로드합니다.

### 8단계. SHA-256 체크섬 생성
단일 파일(2 GB 미만)의 SHA-256 체크섬은 아래 명령어로 계산할 수 있습니다.
- **Windows PowerShell**:
```powershell
Get-FileHash -Path "파일경로\dataset.zip" -Algorithm SHA256
```
- **Windows 명령 프롬프트(CMD)**:
```bat
certutil -hashfile "파일경로\dataset.zip" SHA256
```
- **macOS**:
```bash
shasum -a 256 dataset.zip
```
- **Linux**:
```bash
sha256sum dataset.zip
```
계산된 64자리 16진수 해시 값을 소문자로 복사해 둡니다. 체크섬을 확인하지 않은 경우 빈 문자열(`""`)로 두며, 임의의 값을 적지 않습니다.

### 9단계. Release 게시
첨부 파일 업로드가 100% 완료되면 하단의 **Publish release** 버튼을 클릭해 공개 Release로 게시합니다.
- 게시된 화면의 **Assets** 목록에서 각 파일 링크를 마우스 오른쪽 버튼으로 클릭하고 **링크 주소 복사**를 선택해 실제 다운로드 URL을 복사해 둡니다. (형식: `https://github.com/<OWNER>/<REPO>/releases/download/<태그>/<파일명>`)

### 10단계. `data/datasets.json` 수정
Repository 상단 **Code** 탭으로 돌아와 `data/datasets.json` 파일을 클릭한 뒤, 오른쪽 상단의 연필 아이콘(**Edit this file**)을 눌러 웹 편집기를 엽니다.

### 11단계. 데이터셋 다국어 제목, 설명 및 `programs` 배열 입력
기존 항목을 복사해 배열 안에 새 데이터셋 항목을 추가하고 `id`, `slug`, `category`, `programs`, `tags`, `version`, `updatedAt`, `license`, `source`와 5개 언어(`en`, `ko`, `zh-cn`, `zh-tw`, `ja`)의 `translations`를 작성합니다.
- **여러 교육 과정에 동시 노출(`programs` 배열)**: 하나의 데이터셋을 여러 교육 과정에 함께 노출하려면 `programs` 배열에 해당 과정 ID를 모두 넣습니다. (예: `"programs": ["deep-learning", "computer-vision", "image-classification"]`)
- 특정 언어 번역이 아직 준비되지 않았다면 영어(`en`)를 먼저 정확히 작성하세요. 포털이 누락된 언어를 자동으로 영어로 대체 표시합니다.
- 확인할 수 없는 수치(`rowCount`, `imageCount`)는 임의로 적지 않고 `null`로 둡니다.

### 12단계. 다운로드 URL 등록
9단계에서 복사한 실제 GitHub Releases 파일 URL과 8단계에서 계산한 `sha256` 값을 `files` 배열에 입력합니다.
```json
"files": [
  {
    "name": "metal-surface-images.zip",
    "url": "https://github.com/OWNER/REPO/releases/download/metal-surface-classification-v1.0.0/metal-surface-images.zip",
    "size": "1.05 GB",
    "sha256": "여기에_64자리_SHA256_입력"
  }
]
```
- 분할 파일인 경우 `splitArchive`의 `originalSha256`, `restoreScriptUrl`, `checksumFileUrl`도 함께 입력합니다.
- URL을 아직 올리지 않았다면 `""`(빈 문자열)로 두면 포털에서 자동으로 "준비 중"으로 안전하게 표시됩니다.

### 13단계. 공개 상태 변경
모든 정보와 URL 입력이 끝나면 `status` 값을 확인합니다.
- `"published"`: 일반 사용자에게 공개됨
- `"draft"`: 공개 화면에서 숨김(검토 중)
편집이 끝나면 오른쪽 상단 **Commit changes...** 버튼을 클릭하고 간단한 변경 메모를 입력한 뒤 `main` 브랜치에 저장합니다.

### 14단계. 기존 데이터셋 버전 업데이트
데이터셋 파일이 개선되거나 변경되었을 때는 아래 순서를 따릅니다.
- 2~9단계를 반복해 새 태그(예: `v1.1.0`)로 **새 Release**를 게시합니다.
- `data/datasets.json`에서 해당 데이터셋의 `version`, `releaseTag`, `updatedAt`, `files` URL 및 `sha256`을 새 Release 값으로 갱신하고 커밋합니다.

### 15단계. GitHub Pages 배포 결과 확인
- `main` 브랜치에 커밋하면 **Actions** 탭에서 자동 배포 워크플로(`Deploy KASTLE Dataset Portal to GitHub Pages`)가 실행됩니다.
- 초록색 체크 표시가 완료되면 GitHub Pages 기본 주소(`https://<OWNER>.github.io/<REPO>/`)에 접속해 새 데이터셋 노출, 검색, 5개 언어 표시, 실제 파일 다운로드를 확인합니다.

### 16단계. 잘못 게시한 데이터셋의 비공개 전환
오류가 있거나 공개 권한 재확인이 필요한 데이터셋은 즉시 숨길 수 있습니다.
- `data/datasets.json`에서 해당 항목의 `"status": "published"`를 `"status": "draft"`로 수정하고 `main` 브랜치에 커밋합니다.
- 배포가 완료되면 포털 목록과 상세 페이지에서 즉시 제외됩니다.
- 파일 자체의 외부 다운로드까지 차단해야 한다면 **Releases** 메뉴에서 해당 Release를 삭제하거나 Draft 상태로 전환하세요.

## 배포 전 최종 체크리스트
- [ ] `data/datasets.json`의 JSON 문법 오류가 없는지 확인 (쉼표 누락/초과 주의)
- [ ] `id` 중복 및 지원하지 않는 카테고리명 사용 여부 확인 (`scripts/validate-catalog.ps1`)
- [ ] 모든 공개(`published`) 항목의 `license`와 `source`가 확인되었는지 점검
- [ ] 2 GB 초과 파일은 1.9 GB 이하로 분할되어 있고, 복원 후 원본 SHA-256이 일치하는지 확인
- [ ] 개인정보·비공개 의료정보·영업비밀이 포함되지 않았는지 최종 확인
