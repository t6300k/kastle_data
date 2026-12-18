# KASTLE Global Dataset Portal
KASTLE AI·머신러닝 교육 프로그램에서 사용하는 실습용 데이터셋을 국내외 학습자에게 무료로 제공하는 정적 글로벌 데이터셋 포털입니다.

## 핵심 특징
- **서버·DB·유료 CDN 없음**: 순수 HTML5, CSS3, Vanilla JavaScript, JSON으로 구성된 정적 웹사이트
- **교육 과정 중심 2컬럼 UI**: 좌측 교육 과정별 대분류 선택 + 우측 검색·형식·정렬·가로형 로우 카드·페이지네이션
- **5개 언어 지원**: English(`/en/`), 한국어(`/ko/`), 简体中文(`/zh-cn/`), 繁體中文(`/zh-tw/`), 日本語(`/ja/`), 브라우저 언어 자동 감지 및 번역 누락 시 영어 자동 대체
- **GitHub Pages + GitHub Releases 분리 운영**: 웹사이트 소스는 Repository에, 실제 데이터셋 파일은 공개 GitHub Releases에 업로드
- **2GB 초과 대용량 분할 배포**: 1.9 GB 단위 단순 바이너리 분할(`part01`, `part02`...), Windows `.bat` 및 macOS/Linux 복원 명령어, SHA-256 체크섬 검증 안내 지원
- **비개발자 친화 운영**: HTML 수정 없이 `data/datasets.json` 편집만으로 신규 데이터셋 추가·수정·비공개 전환 가능 (자세한 절차는 [ADMIN_GUIDE.md](ADMIN_GUIDE.md) 참고)

## 폴더 구조
```text
.
├── index.html                  # 루트 언어 자동 감지 및 리다이렉트
├── en/ ko/ zh-cn/ zh-tw/ ja/   # 5개 언어 정적 HTML 진입점
├── assets/
│   ├── css/                    # style.css, responsive.css
│   ├── js/                     # i18n.js, dataset.js, search.js, download.js, app.js
│   └── images/                 # logo.svg
├── data/
│   ├── site-config.json        # GitHub 소유자/저장소 설정
│   ├── categories.json         # 교육 과정별 카테고리 정의
│   ├── datasets.json           # 데이터셋 카탈로그
│   └── about.json              # 편집 가능한 포털 소개 콘텐츠
├── locales/                    # 5개 언어 UI 번역 JSON
├── scripts/
│   ├── validate-catalog.ps1    # 카탈로그 JSON 무결성 검증 스크립트
│   └── prepare-release.ps1     # 1.9 GB 분할·SHA256SUMS·RESTORE-WINDOWS.bat 생성기
├── robots.txt
├── sitemap.xml
├── README.md
└── ADMIN_GUIDE.md
```
실제 데이터셋 원본 파일(`dataset/`)은 `.gitignore`에 의해 Git Repository에 포함되지 않습니다.

## 로컬 실행 및 검증
- **로컬 미리보기**: 프로젝트 루트에서 정적 서버를 실행한 뒤 브라우저로 접속합니다.
```powershell
python -m http.server 8000
```
브라우저에서 `http://localhost:8000/` 또는 `http://localhost:8000/ko/`에 접속합니다.
- **카탈로그 유효성 검증**:
```powershell
powershell -ExecutionPolicy Bypass -File scripts/validate-catalog.ps1
```
- **2GB 초과 대용량 파일 분할 패키징 예시**:
```powershell
powershell -ExecutionPolicy Bypass -File scripts/prepare-release.ps1 `
  -InputFile "dataset\흉부 엑스레이\chest_xray.zip" `
  -OutputDir "release-staging\chest-xray-v1.0.0" `
  -BaseName "chest-xray"
```

## 배포 및 운영 안내
- 호스팅 주소: 별도 사용자 지정 도메인 없이 GitHub Pages 기본 주소(`https://<OWNER>.github.io/<REPOSITORY>/`)를 사용합니다.
- 관리자 운영 매뉴얼(Release 생성, 파일 분할, SHA-256 생성, JSON 수정, 비공개 전환): [ADMIN_GUIDE.md](ADMIN_GUIDE.md)
- 참고: 무료 호스팅 인프라 특성상 서비스 가용성과 다운로드 속도는 GitHub 환경에 따라 달라질 수 있습니다.

## 배포 전 체크리스트 및 미완료(수동 확인) 항목
- [ ] GitHub Repository 생성 및 `data/site-config.json`, `sitemap.xml`, `robots.txt`의 `OWNER_PLACEHOLDER`/`REPO_PLACEHOLDER`를 실제 값으로 교체
- [ ] 각 데이터셋의 공개 권한·개인정보·라이선스·출처 확인 후 `data/datasets.json`의 `VERIFY_BEFORE_PUBLISH` 갱신
- [ ] `dataset/` 폴더의 공개 대상 파일을 GitHub Releases에 업로드(3.64 GB `chest_xray.zip`은 `prepare-release.ps1`로 2분할)하고 실제 다운로드 URL 및 SHA-256을 `data/datasets.json`에 반영
- [ ] `dental-image-review`(`치아 이미지/01.gender.zip`)의 개인정보 비식별화 및 공개 권한 확인 전까지 `status: "draft"` 유지
- [ ] GitHub Pages 활성화 후 실제 배포 URL에서 5개 언어, HTTPS, Release 다운로드 동작 최종 확인
