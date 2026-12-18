# KASTLE Global Dataset Portal

## Antigravity 통합 개발 프롬프트

> 이 문서는 Antigravity에 한 번에 입력해 KASTLE 글로벌 교육용 데이터셋
> 포털을 설계·구현·검증·배포하기 위한 통합 개발 지시서입니다.

------------------------------------------------------------------------

# 1. 프로젝트 목표

KASTLE 교육 프로그램에서 사용하는 AI·머신러닝 실습용 데이터셋을 국내외
사용자에게 제공하는 글로벌 데이터셋 다운로드 포털을 개발한다.

-   서비스명: **KASTLE Global Dataset Portal**
-   목표 주소: `미정`
-   기존 서비스: `kastle.enn.kr`과 완전히 독립적으로 운영
-   핵심 목적: 교육생이 언어 장벽 없이 실습 데이터셋을 검색하고 다운로드
-   운영 목표: 별도 서버·DB·유료 CDN 없이 가능한 한 완전 무료로 운영
-   관리자 목표: 개발자가 아니어도 GitHub 웹 인터페이스에서 데이터셋을
    추가·수정·게시할 수 있도록 구성

가장 중요한 원칙은 **최소한의 기술로 쉽게 만들고, 관리자가 쉽게 운영할
수 있는 서비스**를 구현하는 것이다.

# 2. 확정 기술 스택 및 제약

## 2.1 사용할 기술

-   HTML5
-   CSS3
-   Vanilla JavaScript
-   JSON
-   GitHub Pages
-   GitHub Releases
-   GitHub Actions
-   필요할 경우 가벼운 다국어 라이브러리 또는 자체 JSON 기반 번역 처리

## 2.2 사용하지 않을 기술

다음은 도입하지 않는다.

-   React, Next.js, Vue 등 프론트엔드 프레임워크
-   Node.js 또는 Python 백엔드
-   별도 데이터베이스
-   Cloudflare Workers, Cloudflare R2
-   유료 CDN
-   별도 API 서버
-   사용자 회원가입 및 로그인
-   별도 관리자 웹 애플리케이션

프로젝트는 정적 웹사이트로 구현한다. 불필요한 라이브러리, 빌드 과정,
외부 서비스 의존성을 최소화한다.

## 2.3 중요한 운영 제약

1.  웹사이트 소스와 실제 데이터셋 파일을 분리한다.
2.  웹사이트는 GitHub Pages로 배포한다.
3.  실제 파일은 GitHub Releases에 업로드한다.
4.  데이터셋 정보는 JSON으로 관리한다.
5.  GitHub Releases의 파일당 2 GiB 미만 제한을 준수한다.
6.  2GB를 초과하는 원본 데이터셋은 1.9GB 이하 조각으로 분할하여
    배포한다.
7.  중국 본토 전용 CDN이나 미러는 구축하지 않는다.
8.  GitHub Pages 및 GitHub Releases의 정책·용량·사용 제한을 준수한다.
9.  무료 운영을 목표로 하되, 무료 서비스의 가용성이나 다운로드 속도를
    보장한다고 표현하지 않는다.

# 3. 사용자 및 운영 시나리오

## 3.1 일반 사용자

1.  `서비스 주소` 접속
2.  언어 선택
3.  데이터셋 검색 또는 카테고리 탐색
4.  데이터셋 상세정보 확인
5.  다운로드 버튼 선택
6.  GitHub Releases에서 파일 다운로드
7.  분할 파일인 경우 안내에 따라 원본 복원
8.  필요하면 SHA-256 체크섬 검증

회원가입이나 로그인을 요구하지 않는다.

## 3.2 관리자

1.  GitHub Repository에 접속
2.  Releases 메뉴에서 새 Release 생성
3.  버전 태그와 설명 입력
4.  데이터셋 파일 또는 분할 파일 업로드
5.  Release 게시
6.  Repository의 JSON 카탈로그 수정
7.  변경사항을 main 브랜치에 반영
8.  GitHub Pages 자동 배포 확인

별도 관리자 페이지는 만들지 않는다. 한국어 `ADMIN_GUIDE.md`를 제공해
비개발자도 이 과정을 수행할 수 있도록 한다.

# 4. 브랜드 및 디자인 가이드

## 4.1 디자인 방향

키워드:

-   Clean
-   Minimal
-   Professional
-   Global
-   AI & Data
-   Educational

글로벌 개발자 포털 및 데이터 카탈로그 서비스처럼 전문적이고 정돈된
디자인을 구현한다.

## 4.2 컬러 시스템

  용도               색상
  ------------------ -----------
  Primary            `#2563EB`
  Secondary          `#1E293B`
  Background         `#FFFFFF`
  Surface            `#F8FAFC`
  Border             `#E2E8F0`
  Text               `#0F172A`
  Secondary Text     `#64748B`
  Accent / Success   `#10B981`

## 4.3 UI 원칙

-   전체 배경은 흰색을 기본으로 한다.
-   블루 계열을 주요 강조색으로 사용한다.
-   카드와 표는 간결하게 구성한다.
-   과도한 그라데이션, 애니메이션, 장식은 배제한다.
-   충분한 여백과 명확한 정보 위계를 적용한다.
-   PC와 모바일에 반응형으로 대응한다.
-   키보드 접근성과 명확한 포커스 상태를 제공한다.
-   로고 파일이 제공되지 않았다면 텍스트 기반 KASTLE 로고를 사용한다.
    임의의 공식 로고를 만들어 공식 자산인 것처럼 표현하지 않는다.

# 5. 다국어 지원

다음 5개 언어를 지원한다.

  코드      언어
  --------- ----------
  `en`      English
  `ko`      한국어
  `zh-cn`   简体中文
  `zh-tw`   繁體中文
  `ja`      日本語

## 5.1 기본 언어 및 언어 선택

-   기본 언어는 영어로 설정한다.
-   최초 방문 시 브라우저 언어를 감지한다.
-   지원하지 않는 언어이면 영어를 표시한다.
-   사용자가 직접 선택한 언어는 이후 방문에서도 유지되도록 한다.
-   브라우저 저장소 사용이 불가능해도 사이트가 정상 작동하도록 기본값을
    제공한다.
-   모든 페이지에서 언어 선택기를 쉽게 찾을 수 있도록 한다.

## 5.2 URL 구조

정적 GitHub Pages 환경에서 정상 작동하는 언어별 경로를 제공한다.

-   `/en/`
-   `/ko/`
-   `/zh-cn/`
-   `/zh-tw/`
-   `/ja/`

서버 측 라우팅은 사용하지 않는다. GitHub Pages의 정적 파일 경로만으로
작동하도록 구현한다. 필요하면 각 언어 경로에 정적 HTML 진입 파일을
두거나, 단일 페이지 진입점에서 경로를 해석한다.

GitHub Pages의 프로젝트 경로와 사용자 지정 도메인 양쪽에서 상대경로가
깨지지 않도록 주의한다.

## 5.3 번역 정책

-   UI 메뉴와 버튼 번역은 locale JSON 파일에서 관리한다.
-   데이터셋 제목·설명·학습 목적 등은 데이터셋 JSON의 언어별 필드로
    관리한다.
-   특정 언어 번역이 누락되면 영어 정보를 표시한다.
-   번역되지 않은 필드가 빈 화면으로 나타나지 않도록 한다.
-   언어별 제목과 설명은 실제 의미가 자연스럽도록 작성한다.

# 6. 웹사이트 정보 구조 및 페이지

초기 버전은 다음 페이지로 구성한다.

## 6.1 Home

구성 요소:

-   KASTLE 텍스트 로고
-   상단 내비게이션
-   언어 선택기
-   히어로 영역
-   데이터셋 검색창
-   카테고리 바로가기
-   추천 데이터셋
-   최신 데이터셋
-   KASTLE 소개 영역
-   Footer

메인 카피:

**Datasets for AI Learning**

서브 카피:

**Explore practical datasets for Machine Learning and Deep Learning with
KASTLE.**

주요 버튼:

-   Explore Datasets
-   About KASTLE

## 6.2 Datasets

모든 공개 데이터셋을 카드 또는 목록 형태로 제공한다.

필수 기능:

-   데이터셋 이름·설명·태그 검색
-   카테고리 필터
-   문제 유형 필터
-   파일 형식 필터
-   정렬 기능
-   검색 결과 개수 표시
-   검색 결과가 없을 때 안내
-   필터 초기화

검색은 브라우저에서 JSON 카탈로그를 대상으로 수행한다. 서버 검색 API를
만들지 않는다.

## 6.3 Dataset Detail

각 데이터셋의 상세정보를 제공한다.

필수 표시 항목:

-   Dataset Name
-   Description
-   Category
-   Problem Type
-   Learning Objective
-   File Format
-   File Size
-   Number of Rows 또는 Images
-   Target Column
-   Recommended Models
-   License
-   Source
-   Version
-   Last Updated
-   SHA-256 Checksum
-   Download 버튼

데이터가 없는 항목은 임의로 채우지 말고 `Not provided` 또는 해당 언어의
적절한 안내를 표시한다.

2GB 초과 데이터셋은 분할 파일 목록, 다운로드 순서, 복원 방법을 함께
표시한다.

## 6.4 Categories

다음 카테고리를 기본 제공한다.

1.  Tabular ML
2.  Computer Vision
3.  Image Classification
4.  Object Detection
5.  Time Series
6.  Regression
7.  Classification

카테고리에는 데이터셋 개수를 표시할 수 있다. 개수는 실제 JSON 데이터에서
계산한다.

## 6.5 About

KASTLE 플랫폼과 교육용 데이터셋 제공 목적을 소개한다.

KASTLE의 기능이나 성능에 대한 검증되지 않은 주장을 임의로 만들지 않는다.
확인되지 않은 회사 소개 문구는 편집 가능한 콘텐츠 파일로 분리한다.

# 7. 데이터셋 카탈로그 및 JSON 구조

데이터셋 정보는 JSON 파일로 관리한다. HTML을 수정하지 않고 JSON에 항목을
추가하면 웹사이트에 자동 반영되어야 한다.

권장 파일:

-   `data/datasets.json`
-   `data/categories.json`

## 7.1 데이터셋 JSON 예시

다음은 구조 예시다. 실제 데이터셋의 라이선스, 출처, 크기, 체크섬,
다운로드 URL을 임의로 확정하지 않는다.

``` json
{
  "id": "industrial-defect",
  "slug": "industrial-defect",
  "category": "computer-vision",
  "tags": ["manufacturing", "defect", "classification"],
  "status": "published",
  "featured": true,
  "version": "1.0.0",
  "translations": {
    "en": {
      "title": "Industrial Defect Classification Dataset",
      "description": "A dataset for industrial surface defect classification.",
      "learningObjective": "Train image classification models to identify industrial defects.",
      "target": "defect_class"
    },
    "ko": {
      "title": "산업용 불량 분류 데이터셋",
      "description": "산업 제품의 표면 불량 분류 실습을 위한 데이터셋입니다.",
      "learningObjective": "산업용 이미지 분류 모델을 학습합니다.",
      "target": "불량 유형"
    },
    "zh-cn": {
      "title": "工业缺陷分类数据集",
      "description": "用于工业产品表面缺陷分类的数据集。",
      "learningObjective": "训练工业图像分类模型。",
      "target": "缺陷类别"
    },
    "zh-tw": {
      "title": "工業瑕疵分類資料集",
      "description": "用於工業產品表面瑕疵分類的資料集。",
      "learningObjective": "訓練工業影像分類模型。",
      "target": "瑕疵類別"
    },
    "ja": {
      "title": "産業用欠陥分類データセット",
      "description": "産業製品の表面欠陥分類用データセットです。",
      "learningObjective": "産業画像分類モデルを学習します。",
      "target": "欠陥クラス"
    }
  },
  "problemType": "classification",
  "format": ["ZIP"],
  "fileSize": "1.2 GB",
  "rowCount": null,
  "imageCount": null,
  "models": ["CNN", "Random Forest"],
  "license": "VERIFY_BEFORE_PUBLISH",
  "source": "VERIFY_BEFORE_PUBLISH",
  "releaseTag": "industrial-defect-v1.0.0",
  "files": [
    {
      "name": "dataset.zip",
      "url": "https://github.com/OWNER/REPOSITORY/releases/download/industrial-defect-v1.0.0/dataset.zip",
      "size": "1.2 GB",
      "sha256": ""
    }
  ],
  "updatedAt": "YYYY-MM-DD"
}
```

실제 운영 데이터에서는 모든 5개 언어의 번역을 제공한다. 단, 번역이
준비되지 않은 경우 영어 대체 표시가 정상 작동해야 한다.

## 7.2 데이터 검증

사이트 로딩 시 또는 개발 테스트 과정에서 다음을 검증한다.

-   `id` 중복 여부
-   필수 필드 누락 여부
-   지원하지 않는 카테고리 여부
-   잘못된 날짜 형식
-   URL 형식 오류
-   번역 필드 누락
-   공개 상태가 아닌 데이터의 노출 여부
-   파일 목록이 비어 있는 경우의 처리

`status`가 `published`인 데이터셋만 일반 사용자에게 노출한다.

초안·비공개 데이터는 공개 화면에서 제외한다.

# 8. GitHub Releases 파일 배포

실제 데이터셋 파일은 웹사이트 Repository에 저장하지 않는다. GitHub
Releases에 업로드한다.

## 8.1 파일 제한 준수

GitHub Releases의 개별 파일 제한은 2 GiB 미만이다.

따라서 2GB를 초과하는 원본 파일은 1.9GB 이하의 조각으로 분할한다. 파일
크기 제한을 초과하는 파일을 업로드하려고 시도하지 않는다.

GitHub의 정책과 제한은 배포 시점의 공식 문서를 다시 확인한다.

## 8.2 분할 파일 구조 예시

``` text
industrial-defect-v1.0.0/
├── industrial-defect.part01
├── industrial-defect.part02
├── industrial-defect.part03
├── SHA256SUMS.txt
├── RESTORE-WINDOWS.bat
└── README.txt
```

실제 조각 수는 원본 파일 크기에 따라 결정한다.

## 8.3 다운로드 화면

상세 페이지에서 다음 정보를 제공한다.

-   전체 원본 파일 크기
-   분할 파일 개수
-   각 조각의 파일명과 크기
-   각 조각의 다운로드 버튼
-   다운로드 순서
-   파일 병합 방법
-   SHA-256 검증 방법
-   필요한 디스크 여유 공간 안내

분할 파일은 순서가 바뀌지 않도록 `part01`, `part02`와 같은 이름을
사용한다.

## 8.4 복원 안내

Windows 사용자를 위해 복원용 `.bat` 파일을 제공할 수 있다. macOS/Linux
사용자를 위해 셸 명령어도 안내한다.

복원 방법은 실제 분할 방식과 일치해야 한다.

-   단순 바이너리 분할 방식이면 바이너리 연결 명령을 사용한다.
-   7-Zip 분할 압축 방식이면 7-Zip으로 첫 번째 조각을 열어 복원하도록
    안내한다.
-   서로 다른 분할 방식을 혼용하지 않는다.

Windows 예시(단순 바이너리 분할 파일인 경우):

``` bat
copy /b industrial-defect.part01+industrial-defect.part02+industrial-defect.part03 industrial-defect.zip
```

macOS/Linux 예시(단순 바이너리 분할 파일인 경우):

``` bash
cat industrial-defect.part* > industrial-defect.zip
```

이 명령은 파일 조각이 단순 바이너리 분할 방식일 때만 사용한다. 실제 파일
형식과 조각 수에 맞게 복원 안내를 생성한다.

## 8.5 SHA-256

각 원본 파일 또는 각 조각의 SHA-256 체크섬을 제공할 수 있도록 한다.

-   체크섬 값이 없는 경우 검증 완료로 표시하지 않는다.
-   체크섬 계산 방법을 운영 매뉴얼에 설명한다.
-   다운로드된 원본의 체크섬과 게시된 값을 비교하도록 안내한다.
-   브라우저에서 대용량 파일 전체를 메모리에 올려 체크섬을 계산하는
    기능은 구현하지 않는다.

## 8.6 다운로드 URL

-   실제 GitHub Releases URL을 JSON에 명시한다.
-   URL을 임의로 생성하거나 검증하지 않은 링크를 정상 링크처럼 표시하지
    않는다.
-   URL이 누락되었으면 다운로드 버튼 대신 준비 중 안내를 표시한다.
-   릴리스 태그와 파일명이 변경되면 JSON의 URL도 함께 갱신한다.
-   공개 Release만 다운로드 대상으로 사용한다.

# 9. 관리자 운영 가이드

별도 관리자 페이지는 개발하지 않는다.

`ADMIN_GUIDE.md`를 한국어로 작성한다.

다음 내용을 초보자도 따라 할 수 있도록 단계별로 설명한다.

1.  GitHub Repository 접속
2.  Releases 메뉴 이동
3.  새 Release 생성
4.  버전 태그 입력 규칙
5.  Release 제목과 설명 작성
6.  파일 업로드
7.  2GB 초과 파일 분할
8.  SHA-256 체크섬 생성
9.  Release 게시
10. `datasets.json` 수정
11. 데이터셋 다국어 제목 및 설명 입력
12. 다운로드 URL 등록
13. 공개 상태 변경
14. 기존 데이터셋 버전 업데이트
15. GitHub Pages 배포 결과 확인
16. 잘못 게시한 데이터셋의 비공개 전환

## 9.1 버전 규칙

예시:

-   `industrial-defect-v1.0.0`
-   `industrial-defect-v1.1.0`
-   `industrial-defect-v2.0.0`

기존 파일을 무조건 덮어쓰기보다 새 버전을 게시한다. 기존 버전은 호환성과
재현성을 위해 가능한 한 유지한다.

## 9.2 파일 보안 및 공개 범위

GitHub Releases는 공개 배포용으로 사용한다.

-   개인정보, 비공개 의료정보, 영업비밀을 업로드하지 않는다.
-   원본 데이터의 공개 권한과 라이선스를 확인한다.
-   공개가 허용된 파일만 게시한다.
-   업로드 전에 악성 파일 여부와 파일 무결성을 확인한다.
-   관리 권한은 필요한 관리자에게만 부여한다.

# 10. 프로젝트 폴더 구조

다음 구조를 기준으로 구성한다.

``` text
kastle-global-dataset/
│
├── index.html
├── README.md
├── ADMIN_GUIDE.md
├── CNAME
├── sitemap.xml
├── robots.txt
├── favicon.ico
│
├── en/
│   └── index.html
├── ko/
│   └── index.html
├── zh-cn/
│   └── index.html
├── zh-tw/
│   └── index.html
├── ja/
│   └── index.html
│
├── assets/
│   ├── css/
│   │   ├── style.css
│   │   └── responsive.css
│   ├── js/
│   │   ├── app.js
│   │   ├── i18n.js
│   │   ├── dataset.js
│   │   ├── search.js
│   │   └── download.js
│   └── images/
│       └── logo.svg
│
├── data/
│   ├── datasets.json
│   └── categories.json
│
├── locales/
│   ├── en.json
│   ├── ko.json
│   ├── zh-cn.json
│   ├── zh-tw.json
│   └── ja.json
│
└── .github/
    └── workflows/
        └── deploy.yml
```

실제 데이터셋 파일은 이 Repository에 넣지 않는다.

구현 중 더 단순하고 안정적인 구조가 있다면 폴더 구조를 조정할 수 있으나,
프레임워크나 백엔드를 추가하지 않는다.

# 11. SEO 및 접근성

다음 항목을 구현한다.

-   언어별 페이지 title
-   언어별 meta description
-   Open Graph 메타태그
-   favicon
-   sitemap.xml
-   robots.txt
-   hreflang
-   Semantic HTML
-   이미지 alt 텍스트
-   키보드 접근성
-   명확한 포커스 표시
-   충분한 색상 대비
-   모바일 반응형

사용자 지정 도메인에서 sitemap과 canonical URL이 올바르게 작동하도록
한다.

# 12. GitHub Pages 배포

## 12.1 배포 방식

-   기본 브랜치: `main`
-   GitHub Actions로 자동 배포
-   사용자 지정 도메인: `미정`
-   HTTPS 활성화

GitHub Actions는 GitHub Pages 공식 권장 배포 방식을 참고한다.

## 12.2 DNS 주의사항

도메인은 미정이다.

도메인 DNS 공급자가 어디인지 확인한 후 구체적인 레코드를 안내한다. DNS
공급자를 확인하지 않은 상태에서 기존 레코드를 변경하지 않는다.

## 12.3 CNAME

사용자 지정 도메인은 미정이다.

# 13. 테스트 및 품질 검증

다음 항목을 모두 테스트한다.

## 기능 테스트

1.  5개 언어가 정상 표시되는가?
2.  브라우저 언어 감지가 작동하는가?
3.  사용자가 언어를 변경할 수 있는가?
4.  언어 변경 후 현재 페이지 맥락이 유지되는가?
5.  데이터셋 검색이 정상 작동하는가?
6.  카테고리 필터가 정상 작동하는가?
7.  파일 형식 필터가 정상 작동하는가?
8.  정렬 기능이 정상 작동하는가?
9.  데이터셋 상세정보가 정상 표시되는가?
10. 번역 누락 시 영어 대체 표시가 되는가?
11. 비공개 데이터셋이 공개 화면에서 제외되는가?
12. 다운로드 링크가 올바른 Release 파일을 가리키는가?
13. 잘못된 URL과 누락된 URL이 적절히 처리되는가?
14. 분할 파일 안내가 실제 복원 방식과 일치하는가?
15. SHA-256 체크섬 안내가 정확한가?

## UI 테스트

-   데스크톱 화면
-   태블릿 화면
-   모바일 화면
-   긴 데이터셋 제목
-   설명이 긴 데이터셋
-   검색 결과 없음
-   파일 정보 누락
-   번역 누락
-   키보드 탐색
-   화면 확대

## 배포 테스트

-   GitHub Actions 성공 여부
-   GitHub Pages 접속
-   사용자 지정 도메인 접속
-   HTTPS 인증서
-   언어별 URL
-   이미지 및 CSS 경로
-   sitemap 및 robots.txt
-   Release 다운로드

실제 네트워크 접근이 불가능한 테스트는 완료했다고 표시하지 말고 수동
검증 항목으로 남긴다.

# 14. 개발 단계 및 진행 방식

전체 개발을 다음 7단계로 나누어 진행한다.

## Phase 1. 프로젝트 구조 및 기본 UI

-   프로젝트 폴더 생성
-   기본 HTML 구성
-   CSS 디자인 시스템 적용
-   Home 화면 구현
-   Datasets 화면 구현
-   상세 화면 기본 레이아웃 구현
-   모바일 반응형 구현

완료 기준: 영어 기준으로 기본 화면이 완성되고 모바일에서도 깨지지 않아야
한다.

## Phase 2. 다국어 기능

-   5개 언어 locale 파일 생성
-   언어 선택기 구현
-   브라우저 언어 감지
-   언어별 URL 처리
-   번역 누락 시 영어 대체
-   데이터셋 번역 정보 표시

완료 기준: 5개 언어에서 모든 주요 페이지와 UI가 정상 표시되어야 한다.

## Phase 3. 데이터셋 카탈로그

-   datasets.json 연동
-   categories.json 연동
-   카드 및 목록 표시
-   검색 기능
-   카테고리 필터
-   파일 형식 필터
-   정렬 기능
-   추천 데이터셋

완료 기준: JSON에 새 항목을 추가하면 사이트에 자동으로 반영되어야 한다.

## Phase 4. 상세 페이지 및 다운로드

-   데이터셋 상세정보
-   다국어 설명
-   Release 링크
-   파일 목록
-   파일 크기 및 버전 표시
-   라이선스 및 출처 표시
-   다운로드 오류 처리

완료 기준: 실제 Release 파일 URL을 사용하여 다운로드할 수 있어야 한다.

## Phase 5. 대용량 파일 지원

-   2GB 초과 파일 분할 안내
-   조각별 다운로드
-   복원 명령어
-   Windows 복원 안내
-   macOS/Linux 복원 안내
-   SHA-256 검증 안내

완료 기준: 테스트용 분할 파일을 실제로 복원하고 원본과 체크섬이
일치하는지 확인해야 한다.

## Phase 6. 최종 검증 및 문서화

-   5개 언어 전수 확인
-   반응형 검증
-   검색 및 필터 검증
-   데이터 오류 처리
-   SEO
-   접근성
-   README.md 작성
-   한국어 ADMIN_GUIDE.md 작성
-   배포 전 체크리스트 작성

완료 기준: 알려진 오류와 미완료 항목이 문서화되어야 한다.

## Phase 7. GitHub Pages 배포

-   GitHub Actions 구성
-   Pages 활성화 안내
-   사용자 지정 도메인 설정
-   CNAME 파일 설정
-   신규 DNS 레코드 안내
-   HTTPS 활성화
-   배포 후 기능 검증

완료 기준: 실제 도메인에서 사이트와 다운로드 기능이 정상 작동해야 한다.

# 15. Antigravity 작업 원칙

1.  먼저 현재 작업 디렉터리와 기존 파일을 확인한다.
2.  기존 파일이 있다면 무조건 덮어쓰지 말고 구조를 먼저 분석한다.
3.  프로젝트 구조와 화면 설계를 먼저 제시한다.
4.  설계 확인 후 Phase 1부터 순서대로 구현한다.
5.  각 Phase가 끝나면 테스트하고 결과를 요약한다.
6.  오류가 발생하면 원인을 확인하고 수정한다.
7.  실제로 검증하지 않은 기능을 완료했다고 보고하지 않는다.
8.  실제 파일과 라이선스 정보를 임의로 만들지 않는다.
9.  실제 GitHub 소유자명, Repository명, 도메인 설정을 모르면 임의로
    확정하지 말고 설정값으로 분리한다.
10. 사용자가 직접 해야 하는 GitHub 설정과 DNS 설정은 단계별로 안내한다.
11. 요구사항에 없는 기능을 임의로 추가하지 않는다.
12. 복잡한 아키텍처를 도입하지 않는다.
13. 모든 페이지와 기능은 정적 웹사이트에서 작동해야 한다.
14. GitHub Pages의 프로젝트 경로와 사용자 지정 도메인 양쪽에서 경로가
    정상 작동하도록 한다.
15. 보안상 위험한 HTML 삽입을 피하고, JSON 데이터는 안전하게 렌더링한다.

# 16. 최종 산출물

개발 완료 시 다음 결과물을 제공한다.

-   동작하는 KASTLE Global Dataset Portal
-   5개 언어 웹사이트
-   데이터셋 검색 및 필터
-   데이터셋 상세 페이지
-   GitHub Releases 다운로드 연동
-   대용량 분할 파일 다운로드 및 복원 안내
-   SHA-256 검증 안내
-   GitHub Pages 자동 배포 설정
-   README.md
-   한국어 ADMIN_GUIDE.md
-   테스트 결과 및 미완료 항목 목록
-   실제 배포를 위한 DNS 설정 안내

# 17. 최종 성공 기준

다음 조건을 충족해야 프로젝트가 완료된 것으로 판단한다.

-   해외 사용자가 영어 및 4개 추가 언어로 사이트를 이용할 수 있다.
-   사용자는 회원가입 없이 데이터셋을 검색하고 다운로드할 수 있다.
-   관리자는 GitHub 웹 인터페이스에서 데이터셋을 추가하고 설명을 수정할
    수 있다.
-   실제 파일은 GitHub Releases에서 제공된다.
-   2GB 초과 원본 데이터셋도 분할 파일 방식으로 배포하고 복원할 수 있다.
-   별도 서버와 데이터베이스가 없다.
-   유료 CDN을 사용하지 않는다.
-   GitHub Pages와 GitHub Releases의 정책 및 제한을 준수한다.
-   PC와 모바일에서 정상 작동한다.
-   기존 `kastle.enn.kr` 서비스에 영향을 주지 않는다.

------------------------------------------------------------------------

# Antigravity 최초 실행 지시

위 요구사항 전체를 숙지한 후 다음 순서로 작업하라.

**첫 번째:** 현재 작업 환경을 확인하고 프로젝트 폴더 구조와 구현 계획을
제시한다.

**두 번째:** 요구사항 간 충돌이나 GitHub Pages에서 구현할 수 없는 사항이
있는지 사전에 검토한다.

**세 번째:** Phase 1을 구현한다.

**네 번째:** Phase 1 테스트 결과를 보고하고 다음 단계 진행을 준비한다.

사용자가 별도 요청하지 않는 한 한 번에 복잡한 기능을 모두 구현하지
않는다. 각 단계의 결과를 확인하면서 안정적으로 완성한다.

최종 목표는 대규모 플랫폼이 아니라, **KASTLE 교육생을 위한 단순하고
전문적인 글로벌 데이터셋 다운로드 포털**이다.
