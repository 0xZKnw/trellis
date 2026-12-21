use super::*;
use crate::memory::batch;
const DISCORD: &str = "scripts.discord_release";
const TELEGRAM: &str = "scripts.telegram_release";
const GUILD: &str = "1570070985166561431";
const CHANNEL: &str = "1570071819631730800";
const ROLE: &str = "1570070985166561432";
const CHAT: &str = "@mlxl3";
const TOKEN: &str = "123456789:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

fn release(bot: &str) -> Value {
    let (tag, title, body) = if bot == DISCORD {
        (
            "v2.0.0-beta.14",
            "MLXL3 Desktop beta 14",
            "## Changes\n- Better model cards",
        )
    } else {
        (
            "v2.4.1",
            "MLXL3 Desktop 2.4.1 — new fonts",
            "# MLXL3 Desktop 2.4.1\n\nNew interface font.\n\n## Changes\n- More",
        )
    };
    json!({"id":123456,"draft":false,"prerelease":bot==DISCORD,"tag_name":tag,"name":title,"body":body,
        "html_url":format!("https://github.com/0xZKnw/trellis/releases/tag/{tag}")})
}

fn updated(base: &Value, patch: Value) -> Value {
    let mut r = base.clone();
    r.as_object_mut()
        .unwrap()
        .extend(patch.as_object().unwrap().clone());
    r
}

#[test]
fn identifiers_and_bad_events() {
    for (bot, target, invalid) in [
        (DISCORD, ROLE, &["invalid"][..]),
        (
            TELEGRAM,
            CHAT,
            &["mlxl3", "@ab", "@1abcde", "-123", "@mlxl3\n", ""][..],
        ),
    ] {
        let r = release(bot);
        let mut args = Vec::new();
        for update in [
            json!({"draft":true}),
            json!({"draft":null}),
            json!({"tag_name":"../escape"}),
            json!({"id":true}),
            json!({"id":0}),
            json!({"html_url":"https://example.com/"}),
            json!({"body":[]}),
            json!({"name":42}),
        ] {
            args.push(json!([updated(&r, update), target]));
        }
        args.extend(invalid.iter().map(|t| json!([r, t])));
        for (i, row) in calls(bot, "release_message", &args).iter().enumerate() {
            assert_eq!(
                row["error"],
                if matches!(i, 6 | 7) {
                    "TypeError"
                } else {
                    "ValueError"
                },
                "{}",
                args[i]
            );
        }
    }
    for (bot, name, valid, invalid) in [
        (
            DISCORD,
            "snowflake",
            vec!["1".repeat(17), "9".repeat(20)],
            vec![
                "1".repeat(16),
                "1".repeat(21),
                "1".repeat(17) + "a",
                "１２３４５６７８９０１２３４５６７".into(),
            ],
        ),
        (
            TELEGRAM,
            "bot_token",
            vec![TOKEN.into()],
            vec![
                "".into(),
                "abc".into(),
                "123:short".into(),
                format!("{TOKEN}\n"),
                format!("12345678:{}/x", "A".repeat(35)),
            ],
        ),
        (
            TELEGRAM,
            "chat_id",
            vec!["-1001234567890".into()],
            vec!["-123".into()],
        ),
    ] {
        let args: Vec<_> = valid.iter().chain(&invalid).map(|s| json!([s])).collect();
        for (i, row) in calls(bot, name, &args).iter().enumerate() {
            if i < valid.len() {
                assert_eq!(row["ok"], args[i][0]);
            } else {
                assert_eq!(row["error"], "ValueError");
            }
        }
    }
}

#[test]
fn discord_mentions() {
    let r = release(DISCORD);
    let long = updated(
        &r,
        json!({"name":"🚀".repeat(500),"body":"🌍".repeat(4000)+"@everyone"}),
    );
    let mut args = vec![
        json!([long, ROLE]),
        json!([long, ROLE]),
        json!([updated(&long, json!({"id":123457})), ROLE]),
    ];
    for n in [0, 1, 799, 800, 801, 1999, 4000] {
        args.push(json!([updated(&r, json!({"body":"🌍".repeat(n)})), ROLE]));
    }
    let rows = calls(DISCORD, "release_message", &args);
    for row in &rows {
        let m = &row["ok"];
        let text = m["content"].as_str().unwrap();
        assert!(text.starts_with(&format!("<@&{ROLE}>\n")) && text.encode_utf16().count() <= 2000);
        assert_eq!(m["allowed_mentions"], json!({"parse":[],"roles":[ROLE]}));
        assert_eq!(m["enforce_nonce"], true);
    }
    assert_eq!(rows[0]["ok"]["nonce"], rows[1]["ok"]["nonce"]);
    assert_ne!(rows[0]["ok"]["nonce"], rows[2]["ok"]["nonce"]);
}

#[test]
fn telegram_text() {
    let r = release(TELEGRAM);
    let hostile = "Fix <b>x</b> & <a href='javascript:alert(1)'>y</a>";
    let mut args = vec![
        json!([r, CHAT]),
        json!([updated(&r, json!({"prerelease":true,"body":""})), CHAT]),
    ];
    for (name, body) in [
        (hostile.to_owned(), hostile.to_owned()),
        ("🚀".repeat(500), "🌍".repeat(5000)),
        ("a".repeat(10000), "b".repeat(10000)),
        ("   ".into(), "\n\n# only\n| a |\n```\n".into()),
        ("   ".into(), r["body"].as_str().unwrap().into()),
    ] {
        args.push(json!([updated(&r, json!({"name":name,"body":body})), CHAT]));
    }
    let rows = calls(TELEGRAM, "release_message", &args);
    let text = |i: usize| rows[i]["ok"]["text"].as_str().unwrap();
    assert_eq!(
        text(0),
        "🚀 New release · <b>MLXL3 Desktop 2.4.1 — new fonts</b>\nNew interface font.\n<a href=\"https://github.com/0xZKnw/trellis/releases/tag/v2.4.1\">Release notes</a>"
    );
    assert!(text(1).starts_with("🧪 Prerelease · ") && text(1).lines().count() == 2);
    assert_eq!(text(2).matches("Fix &lt;b&gt;x&lt;/b&gt; &amp; &lt;a href=&#x27;javascript:alert(1)&#x27;&gt;y&lt;/a&gt;").count(),2);
    assert!(text(6).contains("<b>v2.4.1</b>"));
    let tags = regex::Regex::new(r"<[^>]+>").unwrap();
    for (i, row) in rows.iter().enumerate() {
        let m = &row["ok"];
        assert_eq!(m["chat_id"], CHAT);
        assert_eq!(m["parse_mode"], "HTML");
        assert_eq!(m["link_preview_options"], json!({"is_disabled":true}));
        assert_eq!(
            tags.find_iter(text(i))
                .map(|m| m.as_str())
                .collect::<Vec<_>>(),
            [
                "<b>",
                "</b>",
                "<a href=\"https://github.com/0xZKnw/trellis/releases/tag/v2.4.1\">",
                "</a>"
            ]
        );
        let shown = tags
            .replace_all(text(i), "")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&#x27;", "'")
            .replace("&amp;", "&");
        assert!(shown.encode_utf16().count() <= 400 && shown.matches('\n').count() <= 2);
    }
    let mut args = vec![
        json!([""]),
        json!(["# H\n\n| t |\n---\n<img>\n```\n"]),
        json!(["## H\n- **Bold** [link](https://x) `code`\nnext"]),
        json!(["1. First item"]),
        json!(["x".repeat(200)]),
    ];
    let lengths = [99, 100, 101, 199, 200, 201, 1000];
    args.extend(lengths.map(|n| json!(["🌍".repeat(n)])));
    let rows = calls(TELEGRAM, "summary_line", &args);
    for (row, want) in rows
        .iter()
        .zip(["", "", "Bold link code", "First item", &"x".repeat(200)])
    {
        assert_eq!(row["ok"], want);
    }
    for (row, n) in rows[5..].iter().zip(lengths) {
        let s = row["ok"].as_str().unwrap();
        assert!(s.encode_utf16().count() <= 200);
        assert_eq!(s.ends_with('…'), 2 * n > 200);
    }
    let rows = calls(
        TELEGRAM,
        "utf16_prefix",
        &[json!(["a🌍b", 2]), json!(["a🌍b", 3])],
    );
    assert_eq!(rows[0]["ok"], "a");
    assert_eq!(rows[1]["ok"], "a🌍");
}

#[test]
fn simulated_delivery() {
    let script = r#"
import io,sys,json,importlib
from unittest.mock import patch
for name,args,responses in json.load(sys.stdin):
    bot=importlib.import_module(name)
    calls=[]
    class Opener:
        def open(self,req,timeout):
            calls.append([req.get_method(),req.full_url,req.get_header('Authorization'),timeout,json.loads(req.data) if req.data else None])
            result=responses.pop(0)
            if result=='offline': raise OSError('connection failure')
            return io.BytesIO(json.dumps(result).encode())
    with patch.object(bot,'build_opener',side_effect=RuntimeError('unexpected network')):
        try: result={'ok':bot.publish(*args,opener=Opener())}
        except (ValueError,TypeError,OSError) as exc: result={'error':type(exc).__name__}
    print(json.dumps([result,calls]))
"#;
    for bot in [DISCORD, TELEGRAM] {
        let discord = bot == DISCORD;
        let r = release(bot);
        let target = if discord { ROLE } else { CHAT };
        let message = calls(bot, "release_message", &[json!([r, target])])[0]["ok"].clone();
        assert!(message.is_object());
        let published = json!({"action":"published","release":r});
        let base = if discord {
            json!([published, "release", "test-token", "", GUILD, CHANNEL])
        } else {
            json!([published, "release", TOKEN, "", CHAT])
        };
        let role = json!({"id":ROLE,"name":"Update Notifications"});
        let roles = json!([role]);
        let channel = json!({"guild_id":GUILD,"type":0});
        let chat = json!({"ok":true,"result":{"id":-1001234567890i64,"type":"channel","username":"mlxl3"}});
        let sent = if discord {
            json!({"id":"message-1"})
        } else {
            json!({"ok":true,"result":{"message_id":42}})
        };
        let route = if discord {
            vec![roles.clone(), channel]
        } else {
            vec![chat]
        };
        let mut cases = Vec::new();
        let mut expected = Vec::new();
        let mut add = |args: Value, responses: Vec<Value>, outcome: &str, post: bool| {
            expected.push((outcome.to_string(), post, responses.len()));
            cases.push(json!([bot, args, responses]));
        };
        let mut manual = base.clone();
        manual[0] = json!({"inputs":{"tag":r["tag_name"]}});
        manual[1] = json!("workflow_dispatch");
        manual[3] = json!("github-token");
        let mut responses = route.clone();
        responses.push(sent);
        add(base.clone(), responses.clone(), "ok", true);
        responses.insert(0, r.clone());
        add(manual.clone(), responses, "ok", true);
        manual[3] = json!("");
        add(manual.clone(), vec![], "ValueError", false);
        manual[0] = json!({"inputs":null});
        add(manual, vec![], "TypeError", false);
        for (ptr, value) in [
            ("/0/action", json!("edited")),
            ("/0/release/draft", json!(true)),
            ("/2", json!("")),
            ("/4", json!("../bad")),
            ("/0", json!([])),
        ] {
            let mut args = base.clone();
            *args.pointer_mut(ptr).unwrap() = value;
            add(
                args,
                vec![],
                if ptr == "/0" {
                    "TypeError"
                } else {
                    "ValueError"
                },
                false,
            );
        }
        let invalid = if discord {
            vec![
                vec![json!([])],
                vec![json!([role, role])],
                vec![
                    roles.clone(),
                    json!({"guild_id":"999999999999999999","type":0}),
                ],
                vec![roles, json!({"guild_id":GUILD,"type":2})],
            ]
        } else {
            vec![
                vec![json!({"ok":false})],
                vec![json!({"ok":true,"result":{"type":"group","username":"mlxl3"}})],
                vec![json!({"ok":true,"result":{"type":"channel","username":"other"}})],
            ]
        };
        for bad in invalid {
            add(base.clone(), bad, "ValueError", false);
        }
        let mut failures = vec![json!("offline"), json!({})];
        if discord {
            add(base.clone(), vec![json!({})], "TypeError", false);
        } else {
            failures.extend([
                json!({"ok":false,"result":{"message_id":42}}),
                json!({"ok":true}),
                json!({"ok":true,"result":{"message_id":"42"}}),
            ]);
        }
        for failure in failures {
            let mut responses = route.clone();
            responses.push(failure.clone());
            add(
                base.clone(),
                responses,
                if failure == "offline" {
                    "OSError"
                } else {
                    "ValueError"
                },
                true,
            );
        }
        let mut delivery = if discord {
            vec![
                json!([
                    "GET",
                    format!("https://discord.com/api/v10/guilds/{GUILD}/roles"),
                    "Bot test-token",
                    20,
                    null
                ]),
                json!([
                    "GET",
                    format!("https://discord.com/api/v10/channels/{CHANNEL}"),
                    "Bot test-token",
                    20,
                    null
                ]),
                json!([
                    "POST",
                    format!("https://discord.com/api/v10/channels/{CHANNEL}/messages"),
                    "Bot test-token",
                    20,
                    message
                ]),
            ]
        } else {
            vec![
                json!([
                    "GET",
                    format!("https://api.telegram.org/bot{TOKEN}/getChat?chat_id=%40mlxl3"),
                    null,
                    20,
                    null
                ]),
                json!([
                    "POST",
                    format!("https://api.telegram.org/bot{TOKEN}/sendMessage"),
                    null,
                    20,
                    message
                ]),
            ]
        };
        let tag = r["tag_name"].as_str().unwrap();
        delivery.insert(
            0,
            json!([
                "GET",
                format!("https://api.github.com/repos/0xZKnw/trellis/releases/tags/{tag}"),
                "Bearer github-token",
                20,
                null
            ]),
        );
        for (i, (row, (outcome, post, n))) in batch(script, &cases).iter().zip(expected).enumerate()
        {
            if outcome == "ok" {
                assert_eq!(
                    row[0]["ok"],
                    if discord {
                        json!("message-1")
                    } else {
                        json!(42)
                    }
                );
            } else {
                assert_eq!(row[0]["error"], outcome, "{bot} {i}");
            }
            let requests = row[1].as_array().unwrap();
            assert_eq!(requests.len(), n, "{bot} {i}");
            assert_eq!(requests.iter().any(|r| r[0] == "POST"), post);
            let start = usize::from(i != 1);
            assert_eq!(requests, &delivery[start..start + n], "{bot} {i}");
        }
    }
}

#[test]
fn failure_redaction() {
    let dir = tempdir().unwrap();
    for bot in [DISCORD, TELEGRAM] {
        let event = dir.path().join("event.json");
        fs::write(
            &event,
            json!({"action":"published","release":release(bot)}).to_string(),
        )
        .unwrap();
        let secret = if bot == DISCORD {
            "sensitive-test-token"
        } else {
            TOKEN
        };
        let script = r#"
import os,sys,io,json,importlib
from unittest.mock import patch
bot=importlib.import_module(sys.argv[1])
with patch.dict(os.environ,json.loads(sys.argv[2]),clear=True),patch.object(bot,'publish',side_effect=OSError('url bot'+sys.argv[3])) as publish:
    code=bot.main()
    redirect=bot.NoRedirect().redirect_request(None,io.BytesIO(),302,'redirect',{},'https://evil.example')
    print(json.dumps([code,publish.call_count,publish.call_args.args[4],redirect]))
"#;
        let env = json!({"GITHUB_EVENT_PATH":event,"GITHUB_EVENT_NAME":"release","DISCORD_BOT_TOKEN":secret,"DISCORD_GUILD_ID":GUILD,
            "DISCORD_RELEASES_CHANNEL_ID":CHANNEL,"TELEGRAM_BOT_TOKEN":secret,"TELEGRAM_CHAT_ID":""});
        let out = run(
            python().args(["-c", script, bot, &env.to_string(), secret]),
            10,
        );
        assert!(
            out.status.success()
                && !out.stderr.is_empty()
                && !out.stderr.contains(secret)
                && !out.stdout.contains(secret)
        );
        assert_eq!(
            serde_json::from_str::<Value>(&out.stdout).unwrap(),
            json!([1, 1, if bot == DISCORD { GUILD } else { CHAT }, null])
        );
    }
}
