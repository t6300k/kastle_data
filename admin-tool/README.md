# KASTLE Dataset Admin (Rust Desktop App)
KASTLE Global Dataset Portal 관리자 전용 로컬 Windows 데스크톱 애플리케이션입니다. 공개 웹(GitHub Pages)에는 관리자 페이지가 노출되지 않으며, 관리자는 이 앱을 로컬 PC에서 실행해 데이터셋과 교육 과정을 관리합니다.

## 주요 기능
- **파일 선택 및 메타데이터 자동 추출**: 파일명, 표시 용량, 바이트 크기, 파일 형식(CSV/ZIP), CSV 행 수, ZIP 내부 이미지 수, 2 GiB 초과 분할 필요 여부 자동 계산
- **2 GiB 초과 자동 분할 및 GitHub Releases 업로드**: 1.9 GB 단위 단순 바이너리 분할(`part01`, `part02`...), `SHA256SUMS.txt`, `RESTORE-WINDOWS.bat`, `README.txt` 자동 생성 후 GitHub Releases에 직접 스트리밍 업로드(CORS 및 서버리스 용량 제한 없음)
- **교육 과정(`programs`) 다중 매핑 및 관리**: `data/categories.json` 추가·수정·삭제 및 데이터셋 다중 교육 과정 체크박스 관리
- **간결한 5개 언어 입력**: 한국어/English/简体中文/繁體中文/日本語 탭에서 데이터셋 이름과 간단 설명 편집
- **GitHub `main` 브랜치 자동 커밋**: 업로드 완료 후 갱신된 `data/datasets.json` 및 `data/categories.json`을 GitHub에 직접 커밋해 GitHub Pages 자동 배포 트리거

## 빌드 방법 (Windows)
- **사전 요구사항**: Rust (`stable-x86_64-pc-windows-msvc`) + Visual Studio Build Tools의 **Windows 10/11 SDK** 컴포넌트
- **릴리스 빌드 명령**:
```powershell
cargo build --release --manifest-path admin-tool/Cargo.toml
```
- 생성 파일: `admin-tool/target/release/kastle-dataset-admin.exe`
- **로컬 SDK 없이 빌드하기**: GitHub Repository에 푸시한 뒤 **Actions → Build KASTLE Dataset Admin (Windows .exe) → Run workflow**를 실행하면 빌드된 `kastle-dataset-admin.exe`를 Artifact로 바로 다운로드할 수 있습니다.
