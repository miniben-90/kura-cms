# Default theme: interface texts in Korean (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = 본문 바로가기
nav-main = 주 메뉴
nav-main-mobile = 주 메뉴(모바일)
nav-menu = 메뉴
nav-languages = 언어
photos = 사진
photo-count = 사진 { $count }장
albums = 앨범
sub-albums = 하위 앨범
essays = 에세이
atom-feed = Atom 피드

page-not-found = 페이지를 찾을 수 없습니다
# 404 page: `|` in the title starts a new line.
not-found-title = 살짝|프레임 밖으로.
page-not-found-text = 찾으시는 페이지가 이동되었거나 더 이상 존재하지 않습니다. 둘러볼 것은 아직 많습니다.
back-home = 홈으로 돌아가기
browse-albums = 앨범 살펴보기

featured = 추천
latest-photos = 최신 사진
all-photos = 모든 사진
all-albums = 모든 앨범
all-essays = 모든 에세이
no-public-content = 이 사이트에는 아직 공개된 콘텐츠가 없습니다.
no-photos = 아직 사진이 없습니다.
no-albums = 아직 앨범이 없습니다.
no-essays = 아직 에세이가 없습니다.
album-empty = 이 앨범은 비어 있습니다.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = 사진 저널
explore-photos = 사진 둘러보기
see-all = 모두 보기
collections = 컬렉션
explore-albums = 앨범 둘러보기
journal = 저널
latest-essays = 저널에서
featured-eyebrow = 엄선한 사진
set-eyebrow = 사진 컬렉션
album-eyebrow = 앨범
back-to-albums = 모든 앨범
back-to-photos = 모든 사진
tag = 태그
category = 카테고리
# $number: the count written with two digits ("02").
collection-count = 컬렉션 { $number }개

breadcrumb = 이동 경로
pagination = 페이지 탐색
previous = 이전
next = 다음

photo = 사진
photo-previous = 이전 사진
photo-next = 다음 사진
in-the-album = 앨범 내 이동
view-full = 크게 보기
close = 닫기
in-albums = 수록 앨범
technical-data = 촬영 정보
exif-camera = 카메라
exif-lens = 렌즈
exif-focal-length = 초점 거리
exif-aperture = 조리개
exif-exposure = 셔터 속도
exif-iso = ISO
download = 다운로드
download-original = 원본 다운로드
download-size = ({ $width } × { $height } px)
all-rights-reserved = 모든 권리 보유

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = 사진 작품
title-page = { $title } — { $page }페이지
essay = 에세이
feed-essays = { $site } — 에세이

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = 머리글과 바닥글: 제목, 로고 또는 둘 다(로고: 사이트 → 사이트 게시)
    .title = 제목
    .logo = 로고
    .logo_title = 로고와 제목
setting-layout = 그리드 레이아웃
    .masonry = 메이슨리
    .grid = 그리드
setting-photos_per_page = 페이지당 사진 수
setting-home_photos = 홈페이지의 사진 수
setting-essays_per_page = 페이지당 에세이 수
setting-hero_eyebrow = 홈: 제목 위의 작은 라벨(비어 있으면 “{ hero-eyebrow }”, 언어별)
setting-hero_title = 홈: 제목(비어 있으면 사이트 제목, |로 줄 바꿈)
setting-tagline = 바닥글: 사이트 제목 아래의 슬로건
setting-show_exif = EXIF 데이터 표시
setting-protect_images = 이미지 보호(오른쪽 클릭 저장 및 드래그 방지)
