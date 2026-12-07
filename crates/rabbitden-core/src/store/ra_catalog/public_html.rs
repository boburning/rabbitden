use super::{Capture, CapturedHash, invalid, is_rapatches_archive, source_url};
use crate::Result;
use html5ever::tokenizer::{
    BufferQueue, CharacterTokens, EndTag, NullCharacterToken, StartTag, Tag, TagToken, Token,
    TokenSink, TokenSinkResult, Tokenizer, states::RawKind,
};
use serde::{
    Deserialize, Deserializer,
    de::{IgnoredAny, MapAccess, Visitor, value::MapAccessDeserializer},
};
use std::{cell::RefCell, fmt, marker::PhantomData};

pub(super) fn read(bytes: &[u8], captured_at: String) -> Result<Capture> {
    let html = str::from_utf8(bytes).map_err(|_| invalid("The saved hash page must use UTF-8"))?;
    let fields = document_fields(html);
    if fields.ambiguous || fields.in_app_script {
        return Err(invalid(
            "The saved hash page has incomplete or conflicting metadata",
        ));
    }
    let app = fields
        .app
        .as_deref()
        .ok_or_else(|| invalid("The saved hash page is missing its supported hash data"))?;
    let Object(page): Object<Page> = serde_json::from_str(app)
        .map_err(|_| invalid("Invalid supported hash data in the saved page"))?;
    let Object(props) = page.props;
    if props.auth.is_some() {
        return Err(invalid(
            "Save the Supported Game Hashes page while signed out",
        ));
    }
    let Object(game) = props.game;
    let canonical = source_url(i64::from(game.id));
    if page.component != "game/[game]/hashes"
        || page.url != format!("/game/{}/hashes", game.id)
        || !fields.matches_default_canonical(&canonical)
        || props.target_achievement_set.is_some()
    {
        return Err(invalid(
            "Save the default, unfiltered Supported Game Hashes page",
        ));
    }
    let listed_hash_count = fields
        .description
        .as_deref()
        .and_then(|description| supported_count(description, &game.title))
        .ok_or_else(|| invalid("The saved page has no matching supported hash description"))?;
    Ok(Capture {
        format_version: 2,
        system_id: game.system.0.id,
        page_game_id: game.id,
        source_url: canonical,
        title: game.title,
        captured_at,
        listed_hash_count,
        hashes: props
            .hashes
            .into_iter()
            .map(|Object(hash)| CapturedHash {
                md5: hash.md5,
                labels: hash
                    .labels
                    .into_iter()
                    .map(|Object(label)| label.label)
                    .collect(),
                patch_url: hash.patch_url.filter(|url| is_rapatches_archive(url)),
            })
            .collect(),
    })
}

fn document_fields(html: &str) -> Fields {
    let input = BufferQueue::default();
    input.push_back(html.into());
    let tokenizer = Tokenizer::new(Document::default(), Default::default());
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    tokenizer.sink.0.into_inner()
}

pub(super) mod game_overview;
pub(super) mod system_games;

#[derive(Deserialize)]
struct Page {
    component: String,
    url: String,
    props: Object<Props>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Props {
    game: Object<Game>,
    hashes: Vec<Object<SupportedHash>>,
    auth: Option<IgnoredAny>,
    target_achievement_set: Option<IgnoredAny>,
}

#[derive(Deserialize)]
struct Game {
    id: u32,
    title: String,
    system: Object<System>,
}

#[derive(Deserialize)]
struct System {
    id: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SupportedHash {
    md5: String,
    labels: Vec<Object<Label>>,
    patch_url: Option<String>,
}

#[derive(Deserialize)]
struct Label {
    label: String,
}

struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct ObjectVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
            type Value = Object<T>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a JSON object")
            }

            fn visit_map<A: MapAccess<'de>>(
                self,
                map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }

        deserializer.deserialize_map(ObjectVisitor(PhantomData))
    }
}

#[derive(Default, PartialEq, Eq)]
enum Head {
    #[default]
    Before,
    Open,
    Closed,
}

#[derive(Default)]
struct Fields {
    head: Head,
    templates: u32,
    in_raw_text: bool,
    in_app_script: bool,
    ambiguous: bool,
    canonical: Option<String>,
    inertia_canonical: Option<String>,
    description: Option<String>,
    app: Option<String>,
}

#[derive(Default)]
struct Document(RefCell<Fields>);

impl TokenSink for Document {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        let mut fields = self.0.borrow_mut();
        match token {
            TagToken(tag) if tag.kind == StartTag => return fields.start_tag(&tag),
            TagToken(tag) if tag.kind == EndTag => {
                fields.in_raw_text = false;
                match &*tag.name {
                    "head" | "body" | "html" | "br" if fields.templates == 0 => {
                        fields.head = Head::Closed;
                    }
                    "template" => fields.templates = fields.templates.saturating_sub(1),
                    "script" => fields.in_app_script = false,
                    _ => (),
                }
            }
            CharacterTokens(text) => fields.text(&text),
            NullCharacterToken if fields.in_app_script => fields.ambiguous = true,
            NullCharacterToken => fields.text("\0"),
            _ => (),
        }
        TokenSinkResult::Continue
    }
}

impl Fields {
    fn matches_default_canonical(&self, expected: &str) -> bool {
        self.canonical
            .as_deref()
            .or(self.inertia_canonical.as_deref())
            == Some(expected)
            && self
                .inertia_canonical
                .as_deref()
                .is_none_or(|inertia| inertia == expected)
    }

    fn text(&mut self, text: &str) {
        if self.in_app_script {
            if let Some(app) = &mut self.app {
                app.push_str(text);
            }
        } else if !self.in_raw_text
            && self.templates == 0
            && self.head != Head::Closed
            && text
                .bytes()
                .any(|byte| !matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0c))
        {
            // Plain body content implicitly ends the HTML head.
            self.head = Head::Closed;
        }
    }

    fn raw_text(&mut self, kind: RawKind) -> TokenSinkResult<()> {
        self.in_raw_text = true;
        TokenSinkResult::RawData(kind)
    }

    fn start_tag(&mut self, tag: &Tag) -> TokenSinkResult<()> {
        let live = self.templates == 0;
        let name = &*tag.name;
        if live
            && match self.head {
                Head::Before => !matches!(name, "html" | "head"),
                Head::Open => !matches!(
                    name,
                    "html"
                        | "head"
                        | "base"
                        | "basefont"
                        | "bgsound"
                        | "link"
                        | "meta"
                        | "title"
                        | "style"
                        | "script"
                        | "noscript"
                        | "noframes"
                        | "template"
                ),
                Head::Closed => false,
            }
        {
            self.head = Head::Closed;
        }
        match name {
            "head" if live && self.head == Head::Before => self.head = Head::Open,
            "head" if live => self.ambiguous = true,
            "body" if live => self.head = Head::Closed,
            "template" => self.templates += 1,
            "link"
                if live
                    && self.head == Head::Open
                    && attribute(tag, "rel") == Some("canonical") =>
            {
                let canonical = if attribute(tag, "data-inertia").is_some() {
                    &mut self.inertia_canonical
                } else {
                    &mut self.canonical
                };
                self.ambiguous |= !remember(canonical, tag, "href");
            }
            "meta"
                if live
                    && self.head == Head::Open
                    && attribute(tag, "name") == Some("description") =>
            {
                self.ambiguous |= !remember(&mut self.description, tag, "content");
            }
            "script" => {
                if live && attribute(tag, "data-page") == Some("app") {
                    self.in_app_script = true;
                    self.ambiguous |= self.app.is_some()
                        || attribute(tag, "type") != Some("application/json")
                        || tag.had_duplicate_attributes;
                    self.app = Some(String::new());
                }
                return self.raw_text(RawKind::ScriptData);
            }
            "title" | "textarea" => return self.raw_text(RawKind::Rcdata),
            "style" | "xmp" | "iframe" | "noembed" | "noframes" | "noscript" => {
                return self.raw_text(RawKind::Rawtext);
            }
            "plaintext" => return TokenSinkResult::Plaintext,
            _ => (),
        }
        TokenSinkResult::Continue
    }
}

fn attribute<'tag>(tag: &'tag Tag, key: &str) -> Option<&'tag str> {
    tag.attrs
        .iter()
        .find(|attribute| &*attribute.name.local == key)
        .map(|attribute| &*attribute.value)
}

fn remember(slot: &mut Option<String>, tag: &Tag, key: &str) -> bool {
    let Some(value) = attribute(tag, key).filter(|_| !tag.had_duplicate_attributes) else {
        return false;
    };
    match slot {
        Some(saved) => saved == value,
        None => {
            *slot = Some(value.to_owned());
            true
        }
    }
}

fn supported_count(description: &str, title: &str) -> Option<usize> {
    let (count, label) = description.strip_prefix("View the ")?.split_once(' ')?;
    if !count.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let count = count.parse().ok()?;
    let prefix = if count == 1 {
        "supported game hash registered for "
    } else {
        "supported game hashes registered for "
    };
    let described_title = label.strip_prefix(prefix)?.strip_suffix(" achievements.")?;
    (described_title == title).then_some(count)
}

#[cfg(test)]
mod tests {
    use super::super::{RaHashPageRawCopyMatches, matches};
    use crate::{Error, Library, LibraryLocation};

    const SUPPORTED: &str = "00112233445566778899aabbccddeeff";
    const OTHER: &str = "11112222333344445555666677778888";
    const URL: &str = "https://retroachievements.org/game/73/hashes";
    const CAPTURED: &str = "2026-01-01T00:00:00Z";
    const LATER: &str = "2026-01-02T00:00:00Z";
    const DESCRIPTION: &str = r#"<meta content="View the 1 supported game hash registered for Test &amp; Demo achievements." name=description>"#;
    const PAGE: &str = r#"<!doctype html><html><head>
<title>Test &amp; Demo</title><style>body { margin: 0; }</style>
<link href="https://retroachievements.org/game/73/hashes" rel=canonical>
<meta content="View the 1 supported game hash registered for Test &amp; Demo achievements." name=description>
<link rel="canonical" href="https://retroachievements.org/game/73/hashes" data-inertia>
</head><body>
<template><script type=application/json data-page=app>{}</script></template>
<script>const sample = '<script type="application/json" data-page="app">';</script>
<script type=application/json data-page=app>
{"component":"game/[game]/hashes","url":"/game/73/hashes",
"props":{"csrfToken":"not-catalog-data","game":{"id":73,"title":"Test & Demo","system":{"id":7}},
"hashes":[{"md5":"00112233445566778899aabbccddeeff","labels":[{"label":"official"}],
"patchUrl":"https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/NES/demo.zip"}],
"untestedHashes":[{"md5":"11112222333344445555666677778888","labels":[]}]}}
</script></body></html>"#;

    #[tokio::test]
    async fn reviews_supported_rows_without_publishing_the_candidate() {
        const ADDED: &str = "00000000000000000000000000000001";
        const REMOVED: &str = "ffffffffffffffffffffffffffffffff";
        const RAW_HASH: &str = "ce338fe6899778aacfc28414f2d9498b";
        let scratch = tempfile::tempdir().unwrap();
        let database = scratch.path().join("library.sqlite3");
        let location = LibraryLocation::Explicit(database.clone());
        let file = scratch.path().join("hashes.html");
        let with_second = |page: &str, hash: &str| {
            page.replace("1 supported game hash", "2 supported game hashes")
                .replace(
                    "],\n\"untestedHashes\"",
                    &format!(",{{\"md5\":\"{hash}\",\"labels\":[]}}],\n\"untestedHashes\""),
                )
        };

        let local_page = PAGE.replace(SUPPORTED, RAW_HASH);
        std::fs::write(&file, with_second(&local_page, REMOVED)).unwrap();
        let new = location.review_ra_hash_page(&file, CAPTURED).await.unwrap();
        assert!(!database.exists());
        assert!(new.previous.is_none() && new.would_update);
        assert_eq!(new.added.len(), 2);
        assert!(matches!(
            new.raw_copy_matches,
            RaHashPageRawCopyMatches::WorkspaceUnavailable
        ));

        let library = Library::open(&database).await.unwrap();
        let imported = library.import_ra_hash_page(&file, CAPTURED).await.unwrap();
        let games = scratch.path().join("games");
        std::fs::create_dir(&games).unwrap();
        let mut image = vec![0; 16 + 16_384];
        image[..5].copy_from_slice(b"NES\x1a\x01");
        for name in ["present.nes", "old-validator.nes", "changed.nes"] {
            std::fs::write(games.join(name), &image).unwrap();
        }
        library.scan(&games).await.unwrap();
        for entry in library.snapshot().await.unwrap().entries {
            library.identify_ra_copy(&entry.id, 7).await.unwrap();
            if entry.file_name == "old-validator.nes" {
                sqlx::query(
                    "UPDATE ra_copy_hash_observations SET validator_version = 'old' WHERE copy_id = ?",
                )
                .bind(entry.id)
                .execute(&library.pool)
                .await
                .unwrap();
            }
        }
        image[16] = 1;
        std::fs::write(games.join("changed.nes"), &image).unwrap();
        library.scan(&games).await.unwrap();
        let before = library.library_overview().await.unwrap().revision;
        let duplicate = location.review_ra_hash_page(&file, CAPTURED).await.unwrap();
        assert!(!duplicate.would_update && duplicate.added.is_empty());
        assert_eq!(duplicate.candidate.capture_sha256, imported.capture_sha256);

        let revised = with_second(&local_page, ADDED)
            .replace("\"label\":\"official\"", "\"label\":\"translated\"")
            .replace("/NES/demo.zip", "/NES/revised.zip");
        std::fs::write(&file, revised).unwrap();
        assert!(matches!(
            location.review_ra_hash_page(&file, CAPTURED).await,
            Err(Error::InvalidRaCapture(_))
        ));
        let review = location.review_ra_hash_page(&file, LATER).await.unwrap();
        assert_eq!((review.system_id, review.page_game_id), (7, 73));
        assert_eq!(review.source_url, URL);
        assert_eq!(
            review.previous.unwrap().capture_sha256,
            imported.capture_sha256
        );
        assert_eq!(review.candidate.hash_count, 2);
        assert!(review.would_update);
        assert_eq!(review.added[0].ra_hash, ADDED);
        assert_eq!(review.removed[0].ra_hash, REMOVED);
        assert_eq!(review.changed.len(), 1);
        let changed = &review.changed[0];
        assert_eq!(changed.before.ra_hash, RAW_HASH);
        assert_eq!(changed.after.ra_hash, RAW_HASH);
        let RaHashPageRawCopyMatches::Available { counts_by_hash } = review.raw_copy_matches else {
            panic!("Expected saved raw-copy counts for NES");
        };
        assert_eq!(
            counts_by_hash,
            [(ADDED.into(), 0), (REMOVED.into(), 0), (RAW_HASH.into(), 1)].into()
        );
        assert_eq!(changed.before.labels, ["official"]);
        assert_eq!(changed.after.labels, ["translated"]);
        assert!(
            changed
                .before
                .patch_url
                .as_deref()
                .unwrap()
                .ends_with("/demo.zip")
        );
        assert!(
            changed
                .after
                .patch_url
                .as_deref()
                .unwrap()
                .ends_with("/revised.zip")
        );
        assert_eq!(library.library_overview().await.unwrap().revision, before);
        let mut read = library.pool.acquire().await.unwrap();
        assert!(matches(&mut read, 7, ADDED).await.unwrap().is_empty());
        assert!(!matches(&mut read, 7, REMOVED).await.unwrap().is_empty());
        drop(read);
        let applied = library.import_ra_hash_page(&file, LATER).await.unwrap();
        assert_eq!(applied.capture_sha256, review.candidate.capture_sha256);

        let before = library.library_overview().await.unwrap().revision;
        let unsupported = local_page.replace(r#""system":{"id":7}"#, r#""system":{"id":41}"#);
        std::fs::write(&file, unsupported).unwrap();
        let preview = location.review_ra_hash_page(&file, LATER).await.unwrap();
        assert!(!preview.would_update);
        assert_eq!(preview.added[0].ra_hash, RAW_HASH);
        assert!(matches!(
            preview.raw_copy_matches,
            RaHashPageRawCopyMatches::SystemUnavailable
        ));
        assert!(matches!(
            library.import_ra_hash_page(&file, LATER).await,
            Err(Error::InvalidRaCapture(_))
        ));
        assert_eq!(library.library_overview().await.unwrap().revision, before);

        let begin = PAGE.find("\"hashes\":").unwrap() + "\"hashes\":".len();
        let end = PAGE.find(",\n\"untestedHashes\"").unwrap();
        let empty = format!("{}[]{}", &PAGE[..begin], &PAGE[end..])
            .replace("1 supported game hash", "0 supported game hashes");
        std::fs::write(&file, empty).unwrap();
        let empty_time = "2026-01-03T00:00:00Z";
        let withdrawal = location
            .review_ra_hash_page(&file, empty_time)
            .await
            .unwrap();
        assert_eq!(withdrawal.removed.len(), 2);
        assert_eq!(withdrawal.candidate.hash_count, 0);
        library
            .import_ra_hash_page(&file, empty_time)
            .await
            .unwrap();
        let saved_empty = location
            .review_ra_hash_page(&file, empty_time)
            .await
            .unwrap();
        assert_eq!(saved_empty.previous.unwrap().hash_count, 0);
        assert!(!saved_empty.would_update);
    }

    #[tokio::test]
    async fn imports_only_complete_supported_rows_and_keeps_the_last_usable_capture() {
        let scratch = tempfile::tempdir().unwrap();
        let library = Library::open(scratch.path().join("library.sqlite3"))
            .await
            .unwrap();
        let file = scratch.path().join("saved.html");
        std::fs::write(&file, PAGE).unwrap();
        let before = library.library_overview().await.unwrap().revision;
        let imported = library.import_ra_hash_page(&file, CAPTURED).await.unwrap();
        let published = library.library_overview().await.unwrap().revision;
        assert_ne!(published, before);
        assert_eq!((imported.system_id, imported.page_game_id), (7, 73));
        assert_eq!(imported.source_url, URL);
        assert_eq!(imported.hash_count, 1);
        assert!(imported.updated);

        // Changes to document metadata outside the catalog do not change its receipt.
        std::fs::write(&file, PAGE.replace("not-catalog-data", "other-page-data")).unwrap();
        let duplicate = library.import_ra_hash_page(&file, CAPTURED).await.unwrap();
        assert!(!duplicate.updated);
        assert_eq!(duplicate.capture_sha256, imported.capture_sha256);
        assert_eq!(
            library.library_overview().await.unwrap().revision,
            published
        );

        let signed_in = PAGE.replace(
            r#""props":{"csrfToken""#,
            r#""props":{"auth":{"user":{}},"csrfToken""#,
        );
        assert_ne!(signed_in, PAGE);
        std::fs::write(&file, signed_in).unwrap();
        let error = library.import_ra_hash_page(&file, LATER).await.unwrap_err();
        assert!(error.to_string().contains("while signed out"));
        assert_eq!(
            library.library_overview().await.unwrap().revision,
            published
        );

        for invalid in [
            PAGE.replace("1 supported game hash", "2 supported game hashes"),
            PAGE.replace(
                r#""url":"/game/73/hashes""#,
                r#""url":"/game/73/hashes?set=77""#,
            ),
            PAGE.replace(URL, "https://example.org/game/73/hashes"),
            PAGE.replace(
                "</body>",
                "<script data-page=app type=application/json>{}</script></body>",
            ),
            PAGE.replace("name=description", "name=unrelated"),
            PAGE.replace("Test &amp; Demo achievements.", "Another game achievements."),
            PAGE.replace("Test &amp; Demo achievements.", ""),
            PAGE.replace(
                r#""csrfToken":"not-catalog-data""#,
                r#""targetAchievementSet":{"id":10}"#,
            ),
            PAGE.replace(
                r#""hashes":[{"md5":"00112233445566778899aabbccddeeff","labels":[{"label":"official"}],
"patchUrl":"https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/NES/demo.zip"}]"#,
                r#""hashes":[["00112233445566778899aabbccddeeff", [], null]]"#,
            ),
            PAGE.replace(DESCRIPTION, "").replace(
                "</head><body>",
                &format!("</head><body><head>{DESCRIPTION}</head>"),
            ),
            PAGE.replace("<head>", "<head>ordinary body text"),
            PAGE.replace("<head>", "<head></br>"),
        ] {
            assert_ne!(invalid, PAGE);
            std::fs::write(&file, invalid).unwrap();
            let error = library.import_ra_hash_page(&file, LATER).await.unwrap_err();
            assert!(matches!(error, Error::InvalidRaCapture(_)), "{error}");
        }

        let mut connection = library.pool.acquire().await.unwrap();
        let listed = matches(&mut connection, 7, SUPPORTED).await.unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].labels, ["official"]);
        assert_eq!(listed[0].capture_sha256, imported.capture_sha256);
        assert!(matches(&mut connection, 7, OTHER).await.unwrap().is_empty());
        let patch: String = sqlx::query_scalar("SELECT patch_url FROM ra_catalog_hashes")
            .fetch_one(&mut *connection)
            .await
            .unwrap();
        assert_eq!(
            patch,
            "https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/NES/demo.zip"
        );
    }
}
