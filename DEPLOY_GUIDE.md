# KASTLE Global Dataset Portal — 실제 GitHub 배포 상세 가이드 (Phase 7)
이 문서는 로컬에서 개발된 **공개 웹 포털**과 **로컬 Rust 관리자 앱(`kastle-dataset-admin.exe`)**을 GitHub에 올리고, GitHub Pages 기본 주소(`https://<OWNER>.github.io/<REPO>/`)로 실제 서비스를 오픈하는 전체 절차를 단계별로 상세히 안내합니다.

## 배포 전 준비 사항
- GitHub 계정(개인 계정 또는 조직 계정)
- 로컬 PC에 설치된 Git (`git --version`으로 확인)
- 공개할 데이터셋의 라이선스·출처·개인정보 미포함 여부 사전 확인 완료

## 1단계. GitHub Repository 생성
1. GitHub(https://github.com)에 로그인하고 오른쪽 상단 `+` → **New repository**를 클릭합니다.
2. 아래 항목을 입력합니다.
- **Owner**: 사용할 계정 또는 조직명 (예: `kastle-edu`)
- **Repository name**: 저장소 이름 (예: `kastle-dataset-portal`)
- **Visibility**: **Public** 선택 (무료 GitHub Pages와 공개 GitHub Releases 다운로드에 필수)
- **Initialize this repository**: README, `.gitignore`, license 모두 **체크하지 않고 비워 둡니다**. (로컬에 이미 파일이 있기 때문)
3. **Create repository** 버튼을 클릭합니다.
4. 생성된 저장소 주소(`https://github.com/<OWNER>/<REPO>.git`)를 메모해 둡니다.

## 2단계. 설정 파일의 플레이스홀더(`OWNER` / `REPO`) 치환
아래 3개 파일에 들어 있는 `OWNER_PLACEHOLDER`와 `REPO_PLACEHOLDER`를 1단계에서 만든 실제 값으로 교체합니다.
- `data/site-config.json`
```json
{
  "githubOwner": "실제_OWNER",
  "githubRepository": "실제_REPO",
  "pagesBaseUrl": "https://실제_OWNER.github.io/실제_REPO/",
  "defaultLanguage": "en",
  "supportedLanguages": ["en", "ko", "zh-cn", "zh-tw", "ja"]
}
```
- `robots.txt`: `Sitemap:` 줄의 `OWNER_PLACEHOLDER` / `REPO_PLACEHOLDER` 교체
- `sitemap.xml`: 모든 `<loc>` 및 `href`의 `OWNER_PLACEHOLDER` / `REPO_PLACEHOLDER` 교체 (에디터의 모두 바꾸기 기능 권장)

## 3단계. Git 초기화 및 `main` 브랜치 푸시 (대용량 제외 확인 필수)
프로젝트 루트(`q:\V_WORKS\dataset_svc`)에서 PowerShell을 열고 아래 명령을 순서대로 실행합니다.
```powershell
git init -b main
git add .
git status
```
- **중요 확인**: `git status` 출력 목록에 **`dataset/` 폴더나 `.zip` 파일, `admin-tool/target/`이 절대 포함되지 않았는지** 눈으로 확인합니다. (`.gitignore`가 자동 차단합니다.)
- 문제가 없다면 커밋 후 GitHub에 푸시합니다.
```powershell
git commit -m "Initial deploy: KASTLE Global Dataset Portal"
git remote add origin https://github.com/<OWNER>/<REPO>.git
git push -u origin main
```

## 4단계. GitHub Pages 활성화 (GitHub Actions 연동)
1. GitHub Repository 상단 메뉴에서 **Settings** 탭을 클릭합니다.
2. 왼쪽 메뉴에서 **Pages**를 클릭합니다.
3. **Build and deployment** 항목의 **Source** 드롭다운을 `Deploy from a branch`에서 **`GitHub Actions`**로 변경합니다.
4. 상단 **Actions** 탭으로 이동해 `Deploy KASTLE Global Dataset Portal to GitHub Pages` 워크플로가 실행 중인지 확인합니다. (자동 실행되지 않았으면 워크플로를 클릭하고 **Run workflow** 버튼을 누릅니다.)
5. 약 1~2분 뒤 초록색 체크 표시가 뜨면 배포 완료 화면에 표시된 기본 주소(`https://<OWNER>.github.io/<REPO>/`)로 접속합니다.
- 별도 사용자 지정 도메인은 사용하지 않으므로 `CNAME` 파일이나 DNS 설정은 필요하지 않으며, 기본 HTTPS 인증서가 자동 적용됩니다.

## 5단계. GitHub Personal Access Token (PAT) 발급 (Rust 관리자 앱용)
로컬 Rust 관리자 앱(`kastle-dataset-admin.exe`)이 GitHub Releases 자동 업로드와 `data/datasets.json` 자동 커밋을 수행하려면 토큰이 필요합니다.
1. GitHub 오른쪽 상단 프로필 아이콘 → **Settings** → 왼쪽 맨 아래 **Developer settings** 클릭
2. **Personal access tokens → Fine-grained tokens → Generate new token** 클릭
3. 아래 항목을 설정합니다.
- **Token name**: `kastle-dataset-admin`
- **Expiration**: 원하는 만료 기간 (예: 90 days)
- **Repository access**: **Only select repositories** 선택 후 1단계에서 만든 저장소만 지정
- **Permissions → Repository permissions**:
  - **Contents**: `Read and write` (JSON 커밋 및 Release 생성/업로드에 필요)
  - **Metadata**: `Read-only` (자동 선택됨)
4. **Generate token**을 클릭하고 생성된 토큰(`github_pat_...`)을 안전한 곳에 복사해 둡니다. (이 토큰은 절대 코드나 Git에 커밋하지 마세요.)

## 6단계. Rust 관리자 앱으로 데이터셋 업로드 및 게시
1. `admin-tool\target\release\kastle-dataset-admin.exe`를 실행합니다.
2. 상단 입력란에 `Owner`, `Repo`, 5단계에서 발급한 `PAT`를 입력합니다.
3. 왼쪽 목록에서 업로드할 데이터셋을 선택(또는 `+ 새 데이터셋` 클릭)합니다.
4. **파일 선택 및 자동 분석...** 버튼을 눌러 `dataset/` 폴더의 실제 파일을 선택합니다.
- 파일 크기, 형식, CSV 행 수 또는 ZIP 이미지 수, 2 GiB 초과 여부가 자동으로 채워집니다.
5. **다국어 이름 및 간단 설명**, **소속 교육 과정(`programs`)**, **라이선스/출처**, **공개 상태(`published`)**를 확인합니다.
6. **GitHub Releases 자동 분할 업로드 + 게시** 버튼을 클릭합니다.
- 2 GiB 초과 파일(`chest_xray.zip`, 3.64 GB)은 자동으로 1.9 GB 조각(`part01`, `part02`) + `RESTORE-WINDOWS.bat` + `SHA256SUMS.txt` + `README.txt`로 분할되어 업로드됩니다.
- 업로드가 끝나면 실제 다운로드 URL과 SHA-256이 `data/datasets.json`에 자동 반영되고, `업로드 후 GitHub main 자동 커밋`이 체크되어 있으면 `main` 브랜치에 즉시 커밋되어 GitHub Pages가 자동 재배포됩니다.

## 7단계. 배포 후 최종 점검 체크리스트
실제 주소(`https://<OWNER>.github.io/<REPO>/`)에 접속해 아래 항목을 최종 확인합니다.
- [ ] HTTPS 자물쇠 표시 및 루트 접속 시 브라우저 언어 자동 이동 확인
- [ ] 5개 언어(`/en/`, `/ko/`, `/zh-cn/`, `/zh-tw/`, `/ja/`) 전환 및 현재 화면 맥락 유지 확인
- [ ] 왼쪽 교육 과정 대분류 클릭과 상단 교육 과정·형식·정렬 필터 동기화 확인
- [ ] 단일 파일 데이터셋의 실제 GitHub Releases 다운로드 동작 확인
- [ ] 대용량 분할 파일(`chest-xray`) 조각 다운로드 및 복원 명령어·SHA-256 안내 표시 확인
- [ ] 비공개(`draft`) 데이터셋(`dental-image-review`)이 공개 목록에 노출되지 않는지 확인
- [ ] `/sitemap.xml` 및 `/robots.txt` 정상 열림 확인
- [ ] 모바일 브라우저(또는 개발자 도구 F12 모바일 뷰)에서 레이아웃 깨짐 없음 확인
