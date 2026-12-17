//! Unit tests for maxoxide types, filters and builder helpers.
//!
//! Run with: `cargo test`

use crate::{
    RussianTlsExt,
    dispatcher::Filter,
    types::{
        AnswerCallbackBody, Attachment, AttachmentKind, BotInfo, Button, Callback, Chat,
        ChatAdminPermission, ChatMember, ChatStatus, ChatType, ContactAttachmentPayload,
        KeyboardPayload, MarkupElement, MediaAttachmentPayload, Message, MessageBody,
        MessageFormat, NewAttachment, NewCommentBody, NewMessageBody, PhotoToken, Recipient,
        SenderAction, ShareAttachmentPayload, SubscribeBody, Update, UploadType, User, VideoType,
    },
};
use std::{collections::BTreeMap, time::Duration};

// ────────────────────────────────────────────────────────────
// Helper: construct minimal Message
// ────────────────────────────────────────────────────────────

fn make_user(user_id: i64, first_name: &str) -> User {
    User {
        user_id,
        first_name: first_name.into(),
        last_name: None,
        username: None,
        is_bot: Some(false),
        last_activity_time: None,
        description: None,
        avatar_url: None,
        full_avatar_url: None,
        commands: None,
    }
}

fn make_message(chat_id: i64, text: &str) -> Message {
    Message {
        sender: Some(User {
            username: Some("alice".into()),
            ..make_user(1, "Alice")
        }),
        recipient: Recipient {
            chat_id,
            chat_type: ChatType::Dialog,
            user_id: Some(1),
            post_id: None,
        },
        timestamp: 1_700_000_000,
        link: None,
        body: MessageBody {
            mid: "mid_001".into(),
            seq: 1,
            text: Some(text.into()),
            attachments: None,
            markup: None,
        },
        stat: None,
        url: None,
        constructor: None,
    }
}

fn make_callback(payload: &str) -> Update {
    Update::MessageCallback {
        timestamp: 1_700_000_000,
        callback: Callback {
            callback_id: "cb_001".into(),
            user: make_user(2, "Bob"),
            payload: Some(payload.into()),
            timestamp: 1_700_000_000,
        },
        message: None,
        user_locale: None,
    }
}

// ────────────────────────────────────────────────────────────
// Serde round-trips
// ────────────────────────────────────────────────────────────

#[test]
fn test_update_message_created_roundtrip() {
    let json = r#"{
            "update_type": "message_created",
            "timestamp": 1700000000,
            "message": {
                "sender": {"user_id": 1, "name": "Alice"},
                "recipient": {"chat_id": 42, "chat_type": "dialog"},
                "timestamp": 1700000000,
                "body": {"mid": "mid_1", "seq": 1, "text": "hello"}
            }
        }"#;

    let update: Update = serde_json::from_str(json).expect("deserialize Update");
    if let Update::MessageCreated { message, .. } = update {
        assert_eq!(message.chat_id(), 42);
        assert_eq!(message.text(), Some("hello"));
        assert_eq!(message.message_id(), "mid_1");
    } else {
        panic!("Expected MessageCreated");
    }
}

#[test]
fn test_update_message_callback_roundtrip() {
    let json = r#"{
            "update_type": "message_callback",
            "timestamp": 1700000000,
            "callback": {
                "callback_id": "cb_1",
                "user": {"user_id": 2, "name": "Bob"},
                "payload": "btn:ok",
                "timestamp": 1700000000
            }
        }"#;

    let update: Update = serde_json::from_str(json).unwrap();
    if let Update::MessageCallback { callback, .. } = update {
        assert_eq!(callback.payload.as_deref(), Some("btn:ok"));
    } else {
        panic!("Expected MessageCallback");
    }
}

#[test]
fn test_comment_updates_roundtrip_and_expose_common_fields() {
    let comment_message = serde_json::json!({
        "sender": {"user_id": 7, "first_name": "Reader"},
        "recipient": {"chat_id": -42, "chat_type": "channel", "post_id": "post-1"},
        "timestamp": 1_700_000_000,
        "body": {"mid": "comment-1", "seq": 1, "text": "hello"}
    });
    let created: Update = serde_json::from_value(serde_json::json!({
        "update_type": "comment_created",
        "timestamp": 1_700_000_001,
        "message": comment_message
    }))
    .unwrap();

    assert_eq!(created.update_type(), Some("comment_created"));
    assert_eq!(created.timestamp(), Some(1_700_000_001));
    assert_eq!(created.chat_id(), Some(-42));
    assert!(Filter::comment_created().matches(&created));
    assert!(Filter::chat(-42).matches(&created));
    assert!(Filter::text_exact("hello").matches(&created));
    assert!(matches!(
        created,
        Update::CommentCreated { message, .. } if message.body.mid == "comment-1"
    ));

    let edited: Update = serde_json::from_value(serde_json::json!({
        "update_type": "comment_edited",
        "timestamp": 1_700_000_002,
        "message": {
            "sender": {"user_id": 7, "first_name": "Reader"},
            "recipient": {"chat_id": -42, "chat_type": "channel", "post_id": "post-1"},
            "timestamp": 1_700_000_002,
            "body": {"mid": "comment-1", "seq": 2, "text": "edited"}
        }
    }))
    .unwrap();
    assert_eq!(edited.update_type(), Some("comment_edited"));
    assert_eq!(edited.chat_id(), Some(-42));
    assert!(Filter::comment_edited().matches(&edited));

    let removed: Update = serde_json::from_value(serde_json::json!({
        "update_type": "comment_removed",
        "timestamp": 1_700_000_003,
        "message_id": "comment-1",
        "user_id": 7,
        "chat_id": -42,
        "post_id": "post-1"
    }))
    .unwrap();
    assert_eq!(removed.update_type(), Some("comment_removed"));
    assert_eq!(removed.chat_id(), Some(-42));
    assert!(Filter::comment_removed().matches(&removed));
    assert!(matches!(
        removed,
        Update::CommentRemoved {
            message_id,
            user_id: 7,
            post_id,
            ..
        } if message_id == "comment-1" && post_id == "post-1"
    ));
}

#[test]
fn test_bot_admin_permissions_changed_fixture() {
    let update: Update = serde_json::from_str(include_str!(
        "../tests/fixture_bot_admin_permissions_changed.json"
    ))
    .unwrap();

    assert_eq!(update.update_type(), Some("bot_admin_permissions_changed"));
    assert_eq!(update.timestamp(), Some(1_700_000_004));
    assert_eq!(update.chat_id(), Some(-42));
    assert!(Filter::bot_admin_permissions_changed().matches(&update));
    let Update::BotAdminPermissionsChanged {
        user_id: 7,
        bot_id: 8,
        is_channel: true,
        is_admin: true,
        permissions: Some(permissions),
        ..
    } = &update
    else {
        panic!("fixture should deserialize as BotAdminPermissionsChanged");
    };
    assert_eq!(
        permissions,
        &[
            ChatAdminPermission::ReadAllMessages,
            ChatAdminPermission::Unknown("future_permission".into())
        ]
    );

    let permissions_json = serde_json::to_string(permissions).unwrap();
    let restored: Vec<ChatAdminPermission> = serde_json::from_str(&permissions_json).unwrap();
    assert_eq!(restored, *permissions);
}

#[test]
fn test_malformed_known_updates_fall_back_to_unknown() {
    for value in [
        serde_json::json!({
            "update_type": "comment_removed",
            "timestamp": 1_700_000_003,
            "message_id": "comment-1",
            "user_id": 7,
            "chat_id": -42
        }),
        serde_json::json!({
            "update_type": "bot_admin_permissions_changed",
            "timestamp": 1_700_000_004,
            "chat_id": -42,
            "user_id": 7,
            "is_channel": true,
            "is_admin": true,
            "permissions": []
        }),
    ] {
        let expected = value.clone();
        let update: Update = serde_json::from_value(value).unwrap();
        let Update::Unknown { raw, .. } = update else {
            panic!("malformed known update should remain available as raw JSON");
        };
        assert_eq!(raw, expected);
    }
}

#[test]
fn test_update_bot_started_roundtrip() {
    let json = r#"{
            "update_type": "bot_started",
            "timestamp": 1700000000,
            "chat_id": 99,
            "user": {"user_id": 3, "name": "Carol"},
            "payload": "/start"
        }"#;

    let update: Update = serde_json::from_str(json).unwrap();
    assert!(matches!(update, Update::BotStarted { chat_id: 99, .. }));
}

#[test]
fn test_update_chat_id_helper() {
    let message_update = Update::MessageCreated {
        timestamp: 1,
        message: make_message(42, "hello"),
    };
    let bot_added: Update = serde_json::from_value(serde_json::json!({
        "update_type": "bot_added",
        "timestamp": 1,
        "chat_id": -100,
        "user": {"user_id": 3, "first_name": "Carol"},
        "is_channel": false
    }))
    .unwrap();
    let bot_added_without_user: Update = serde_json::from_value(serde_json::json!({
        "update_type": "bot_added",
        "timestamp": 2,
        "chat_id": -101,
        "is_channel": true
    }))
    .unwrap();
    let callback_without_message = make_callback("btn:ok");

    assert_eq!(message_update.chat_id(), Some(42));
    assert_eq!(bot_added.chat_id(), Some(-100));
    assert!(matches!(
        &bot_added,
        Update::BotAdded {
            user: Some(user),
            ..
        } if user.user_id == 3
    ));
    assert!(matches!(
        &bot_added_without_user,
        Update::BotAdded {
            chat_id: -101,
            user: None,
            is_channel: Some(true),
            ..
        }
    ));
    assert_eq!(bot_added_without_user.chat_id(), Some(-101));
    assert_eq!(callback_without_message.chat_id(), None);
}

#[test]
fn test_russian_tls_builder_builds_client() {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .no_proxy()
        .russian_tls()
        .expect("embedded Russian Trusted Root CA should parse")
        .build()
        .expect("client should build with Russian Trusted Root CA");
}

#[test]
fn test_update_message_edited_missing_payload() {
    let json = r#"{
            "update_type": "message_edited",
            "timestamp": 1700000000,
            "message": null
        }"#;

    let update: Update = serde_json::from_str(json).unwrap();
    assert!(matches!(
        update,
        Update::MessageEditedMissing {
            timestamp: 1_700_000_000
        }
    ));
}

#[test]
fn test_update_new_dialog_and_chat_button_variants() {
    let bot_stopped = r#"{
            "update_type": "bot_stopped",
            "timestamp": 1700000000,
            "chat_id": 42,
            "user": {"user_id": 7, "name": "Alice"},
            "user_locale": "en-US"
        }"#;
    let update: Update = serde_json::from_str(bot_stopped).unwrap();
    assert!(matches!(
        update,
        Update::BotStopped {
            chat_id: 42,
            user_locale: Some(_),
            ..
        }
    ));

    let dialog_muted = r#"{
            "update_type": "dialog_muted",
            "timestamp": 1700000001,
            "chat_id": 42,
            "user": {"user_id": 7, "name": "Alice"},
            "muted_until": 1700000100
        }"#;
    let update: Update = serde_json::from_str(dialog_muted).unwrap();
    assert!(matches!(
        update,
        Update::DialogMuted {
            chat_id: 42,
            muted_until: 1_700_000_100,
            ..
        }
    ));

    let chat_created = r#"{
            "update_type": "message_chat_created",
            "timestamp": 1700000002,
            "message_id": "mid_1",
            "start_payload": "payload",
            "chat": {
                "chat_id": 99,
                "type": "chat",
                "status": "active",
                "title": "Created",
                "icon": null,
                "last_event_time": 1700000002,
                "participants_count": 2,
                "is_public": false,
                "description": null
            }
        }"#;
    let update: Update = serde_json::from_str(chat_created).unwrap();
    assert!(matches!(
        update,
        Update::MessageChatCreated {
            message_id,
            start_payload: Some(_),
            ..
        } if message_id == "mid_1"
    ));
}

#[test]
fn test_recipient_keeps_chat_id_and_user_id_distinct() {
    let message = make_message(223_921_237, "hello");
    assert_eq!(message.chat_id(), 223_921_237);
    assert_eq!(message.recipient.user_id, Some(1));
}

#[test]
fn test_recipient_roundtrip_preserves_both_ids() {
    let json = r#"{
            "sender": {"user_id": 5465382, "name": "Konstantin"},
            "recipient": {"chat_id": 223921237, "chat_type": "dialog", "user_id": 5465382},
            "timestamp": 1700000000,
            "body": {"mid": "mid_1", "seq": 1, "text": "hello"}
        }"#;

    let message: Message = serde_json::from_str(json).unwrap();
    assert_eq!(message.chat_id(), 223_921_237);
    assert_eq!(message.recipient.user_id, Some(5_465_382));
}

#[test]
fn test_user_deserializes_first_name_and_legacy_name() {
    let current: User =
        serde_json::from_str(r#"{"user_id":1,"first_name":"Alice","last_name":"Smith"}"#).unwrap();
    assert_eq!(current.display_name(), "Alice Smith");

    let legacy: User = serde_json::from_str(r#"{"user_id":2,"name":"Legacy"}"#).unwrap();
    assert_eq!(legacy.first_name, "Legacy");
    assert_eq!(legacy.display_name(), "Legacy");
}

#[test]
fn test_chat_member_deserializes_first_name_and_legacy_name() {
    let current: ChatMember =
        serde_json::from_str(r#"{"user_id":1,"first_name":"Alice","is_bot":false}"#).unwrap();
    assert_eq!(current.first_name, "Alice");

    let legacy: ChatMember =
        serde_json::from_str(r#"{"user_id":2,"name":"Legacy","is_bot":false}"#).unwrap();
    assert_eq!(legacy.first_name, "Legacy");
}

#[test]
fn test_chat_type_serde() {
    let dialog: ChatType = serde_json::from_str(r#""dialog""#).unwrap();
    let chat: ChatType = serde_json::from_str(r#""chat""#).unwrap();
    let channel: ChatType = serde_json::from_str(r#""channel""#).unwrap();

    assert_eq!(dialog, ChatType::Dialog);
    assert_eq!(chat, ChatType::Chat);
    assert_eq!(channel, ChatType::Channel);

    assert_eq!(
        serde_json::to_string(&ChatType::Dialog).unwrap(),
        r#""dialog""#
    );
}

#[test]
fn test_chat_status_preserves_unknown_values() {
    let status: ChatStatus = serde_json::from_str(r#""future_status""#).unwrap();
    assert_eq!(status, ChatStatus::Unknown("future_status".into()));
    assert_eq!(
        serde_json::to_string(&status).unwrap(),
        r#""future_status""#
    );
}

#[test]
fn test_chat_deserializes_new_channel_fields() {
    let chat: Chat = serde_json::from_str(
        r#"{
            "chat_id": -42,
            "type": "channel",
            "status": "active",
            "title": "News",
            "icon": null,
            "last_event_time": 1700000000,
            "participants_count": 3,
            "owner_id": 1,
            "participants": {"1": 1700000000, "2": 1700000001},
            "is_public": true,
            "link": "@news",
            "description": "Channel",
            "messages_count": 123,
            "pinned_message": null
        }"#,
    )
    .unwrap();

    assert_eq!(chat.participants.as_ref().unwrap()["1"], 1_700_000_000);
    assert_eq!(chat.messages_count, Some(123));
}

#[test]
fn test_upload_type_serialization() {
    // Ensure no "photo" leaks — Max removed it, only "image" is valid.
    assert_eq!(
        serde_json::to_string(&UploadType::Image).unwrap(),
        r#""image""#
    );
    assert_eq!(
        serde_json::to_string(&UploadType::Video).unwrap(),
        r#""video""#
    );
    assert_eq!(
        serde_json::to_string(&UploadType::Audio).unwrap(),
        r#""audio""#
    );
    assert_eq!(
        serde_json::to_string(&UploadType::File).unwrap(),
        r#""file""#
    );
}

#[test]
fn test_message_format_default() {
    let fmt = MessageFormat::default();
    assert_eq!(serde_json::to_string(&fmt).unwrap(), r#""markdown""#);
}

#[test]
fn test_chat_admin_permission_serde() {
    let permission: ChatAdminPermission = serde_json::from_str(r#""read_all_messages""#).unwrap();
    assert_eq!(permission, ChatAdminPermission::ReadAllMessages);

    let unknown: ChatAdminPermission = serde_json::from_str(r#""future_perm""#).unwrap();
    assert_eq!(unknown, ChatAdminPermission::Unknown("future_perm".into()));
    assert_eq!(serde_json::to_string(&unknown).unwrap(), r#""future_perm""#);

    let edit: ChatAdminPermission = serde_json::from_str(r#""edit""#).unwrap();
    assert_eq!(edit, ChatAdminPermission::Edit);
    assert_eq!(serde_json::to_string(&edit).unwrap(), r#""edit""#);

    let delete: ChatAdminPermission = serde_json::from_str(r#""delete""#).unwrap();
    assert_eq!(delete, ChatAdminPermission::Delete);
    assert_eq!(serde_json::to_string(&delete).unwrap(), r#""delete""#);
}

#[test]
fn test_sender_action_serialization() {
    assert_eq!(
        serde_json::to_string(&SenderAction::SendingImage).unwrap(),
        r#""sending_photo""#
    );
    assert_eq!(
        serde_json::to_string(&SenderAction::SendingAudio).unwrap(),
        r#""sending_audio""#
    );
}

#[test]
fn test_subscribe_body_secret_serialization() {
    let body = SubscribeBody {
        url: "https://bot.example.com/webhook".into(),
        update_types: Some(vec!["message_created".into()]),
        version: None,
        secret: Some("my_secret_abc".into()),
    };
    let json = serde_json::to_string(&body).unwrap();
    assert!(json.contains("my_secret_abc"));
    assert!(json.contains("message_created"));
    assert!(!json.contains("version")); // skipped because None
}

#[test]
fn test_subscribe_body_no_secret_skipped() {
    let body = SubscribeBody {
        url: "https://bot.example.com/webhook".into(),
        update_types: None,
        version: None,
        secret: None,
    };
    let json = serde_json::to_string(&body).unwrap();
    // Optional fields with None must be omitted entirely
    assert!(!json.contains("secret"));
    assert!(!json.contains("update_types"));
}

// ────────────────────────────────────────────────────────────
// NewMessageBody builder
// ────────────────────────────────────────────────────────────

#[test]
fn test_new_message_body_text() {
    let body = NewMessageBody::text("Hello, Max!");
    assert_eq!(body.text.as_deref(), Some("Hello, Max!"));
    assert!(body.attachments.is_none());
}

#[test]
fn test_new_message_body_with_keyboard() {
    let keyboard = KeyboardPayload {
        buttons: vec![vec![Button::callback("OK", "btn:ok")]],
    };
    let body = NewMessageBody::text("Choose:").with_keyboard(keyboard);
    let attachments = body.attachments.as_ref().unwrap();
    assert_eq!(attachments.len(), 1);
    assert!(matches!(
        attachments[0],
        NewAttachment::InlineKeyboard { .. }
    ));
}

#[test]
fn test_new_message_body_serialization() {
    let keyboard = KeyboardPayload {
        buttons: vec![vec![
            Button::callback("Yes ✅", "answer:yes"),
            Button::callback("No ❌", "answer:no"),
        ]],
    };
    let body = NewMessageBody::text("Are you sure?")
        .with_keyboard(keyboard)
        .with_format(MessageFormat::Markdown);

    let json = serde_json::to_value(&body).unwrap();
    assert_eq!(json["text"], "Are you sure?");
    assert_eq!(json["format"], "markdown");
    let buttons = &json["attachments"][0]["payload"]["buttons"][0];
    assert_eq!(buttons[0]["type"], "callback");
    assert_eq!(buttons[0]["payload"], "answer:yes");
    assert_eq!(buttons[1]["payload"], "answer:no");
}

#[test]
fn test_button_link_serialization() {
    let btn = Button::link("Docs", "https://dev.max.ru");
    let json = serde_json::to_value(&btn).unwrap();
    assert_eq!(json["type"], "link");
    assert_eq!(json["url"], "https://dev.max.ru");
}

#[test]
fn test_button_open_app_serialization() {
    let btn = Button::open_app_full("Open", "mini_app", Some("payload".into()), Some(123));
    let json = serde_json::to_value(&btn).unwrap();
    assert_eq!(json["type"], "open_app");
    assert_eq!(json["web_app"], "mini_app");
    assert_eq!(json["payload"], "payload");
    assert_eq!(json["contact_id"], 123);
}

#[test]
fn test_button_clipboard_serialization() {
    let btn = Button::clipboard("Copy", "payload");
    let json = serde_json::to_value(&btn).unwrap();
    assert_eq!(json["type"], "clipboard");
    assert_eq!(json["payload"], "payload");
}

#[test]
fn test_button_chat_serialization() {
    let btn = Button::chat_full(
        "Discuss",
        "Message discussion",
        Some("Chat description".into()),
        Some("payload".into()),
        Some(123),
    );
    let json = serde_json::to_value(&btn).unwrap();
    assert_eq!(json["type"], "chat");
    assert_eq!(json["chat_title"], "Message discussion");
    assert_eq!(json["chat_description"], "Chat description");
    assert_eq!(json["start_payload"], "payload");
    assert_eq!(json["uuid"], 123);
}

#[test]
fn test_new_attachment_builders() {
    assert!(matches!(
        NewAttachment::image("image_token"),
        NewAttachment::Image { .. }
    ));
    assert!(matches!(
        NewAttachment::video("video_token"),
        NewAttachment::Video { .. }
    ));
    assert!(matches!(
        NewAttachment::audio("audio_token"),
        NewAttachment::Audio { .. }
    ));
    assert!(matches!(
        NewAttachment::file("file_token"),
        NewAttachment::File { .. }
    ));
}

#[test]
fn test_new_attachment_image_photos_serialization() {
    let mut photos = BTreeMap::new();
    photos.insert("photo-1".into(), PhotoToken::new("photo_token"));

    let json = serde_json::to_value(NewAttachment::image_photos(photos)).unwrap();

    assert_eq!(json["type"], "image");
    assert_eq!(json["payload"]["photos"]["photo-1"]["token"], "photo_token");
    assert!(json["payload"].get("token").is_none());
}

#[test]
fn test_new_message_body_attachment_and_link_builders() {
    let body = NewMessageBody::text("Reply")
        .with_attachment(NewAttachment::file("file_token"))
        .with_reply_to("mid_reply")
        .with_notify(false);

    let json = serde_json::to_value(&body).unwrap();
    assert_eq!(json["text"], "Reply");
    assert_eq!(json["notify"], false);
    assert_eq!(json["link"]["type"], "reply");
    assert_eq!(json["link"]["mid"], "mid_reply");
    assert_eq!(json["attachments"][0]["type"], "file");
}

#[test]
#[allow(deprecated)]
fn test_answer_callback_body_defaults() {
    let body = AnswerCallbackBody {
        callback_id: "cb_123".into(),
        notification: Some("done!".into()),
        ..Default::default()
    };
    assert_eq!(body.callback_id, "cb_123");
    assert!(body.message.is_none());
}

// ────────────────────────────────────────────────────────────
// Filter matching
// ────────────────────────────────────────────────────────────

#[test]
fn test_filter_any() {
    let update = Update::MessageCreated {
        timestamp: 0,
        message: make_message(1, "hi"),
    };
    assert!(Filter::Any.matches(&update));
}

#[test]
fn test_filter_message() {
    let msg_update = Update::MessageCreated {
        timestamp: 0,
        message: make_message(1, "hi"),
    };
    let cb_update = make_callback("btn");

    assert!(Filter::Message.matches(&msg_update));
    assert!(!Filter::Message.matches(&cb_update));
}

#[test]
fn test_filter_callback() {
    let update = make_callback("btn:ok");
    assert!(Filter::Callback.matches(&update));
    assert!(!Filter::Message.matches(&update));
}

#[test]
fn test_filter_command_accepts_arguments_but_not_command_prefixes() {
    let update = Update::MessageCreated {
        timestamp: 0,
        message: make_message(1, "/start payload"),
    };
    assert!(Filter::Command("/start".into()).matches(&update));
    assert!(!Filter::Command("/help".into()).matches(&update));
    let prefixed = Update::MessageCreated {
        timestamp: 0,
        message: make_message(1, "/starter"),
    };
    assert!(!Filter::Command("/start".into()).matches(&prefixed));
    let mentioned = Update::MessageCreated {
        timestamp: 0,
        message: make_message(1, "/start@my_bot payload"),
    };
    assert!(Filter::Command("/start".into()).matches(&mentioned));
}

#[test]
fn test_filter_command_exact() {
    let update = Update::MessageCreated {
        timestamp: 0,
        message: make_message(1, "/help"),
    };
    assert!(Filter::Command("/help".into()).matches(&update));
    assert!(!Filter::Command("/start".into()).matches(&update));
}

#[test]
fn test_filter_callback_payload_exact() {
    let update = make_callback("color:red");
    assert!(Filter::CallbackPayload("color:red".into()).matches(&update));
    assert!(!Filter::CallbackPayload("color:blue".into()).matches(&update));
}

#[test]
fn test_filter_callback_payload_none() {
    let update = Update::MessageCallback {
        timestamp: 0,
        callback: Callback {
            callback_id: "cb".into(),
            user: make_user(1, "X"),
            payload: None, // no payload
            timestamp: 0,
        },
        message: None,
        user_locale: None,
    };
    assert!(!Filter::CallbackPayload("color:red".into()).matches(&update));
}

#[test]
fn test_filter_custom() {
    let update = Update::MessageCreated {
        timestamp: 999,
        message: make_message(42, "test"),
    };
    // Match on timestamp
    let f = Filter::Custom(std::sync::Arc::new(|u| u.timestamp() == Some(999)));
    assert!(f.matches(&update));

    let f2 = Filter::Custom(std::sync::Arc::new(|u| u.timestamp() == Some(0)));
    assert!(!f2.matches(&update));
}

#[test]
fn test_update_timestamp() {
    let ts = 1_700_000_042;
    let update = Update::MessageCreated {
        timestamp: ts,
        message: make_message(1, ""),
    };
    assert_eq!(update.timestamp(), Some(ts));
    assert_eq!(update.timestamp_or_default(), ts);
}

#[test]
fn test_update_unknown_preserves_raw() {
    let json = r#"{
            "update_type": "future_update",
            "timestamp": 1700000000,
            "payload": {"x": 1}
        }"#;

    let update: Update = serde_json::from_str(json).unwrap();
    match update {
        Update::Unknown {
            update_type,
            timestamp,
            raw,
        } => {
            assert_eq!(update_type.as_deref(), Some("future_update"));
            assert_eq!(timestamp, Some(1_700_000_000));
            assert_eq!(raw["payload"]["x"], 1);
        }
        _ => panic!("Expected unknown update"),
    }
}

#[test]
fn test_filter_composition_and_text_filters() {
    let update = Update::MessageCreated {
        timestamp: 0,
        message: make_message(42, "ping payload"),
    };

    let filter = Filter::message() & Filter::chat(42) & Filter::text_contains("ping");
    assert!(filter.matches(&update));
    assert!(Filter::text_exact("ping payload").matches(&update));
    assert!(Filter::text_regex("^ping").unwrap().matches(&update));
    assert!((!Filter::chat(7)).matches(&update));
}

// ────────────────────────────────────────────────────────────
// Attachment serde
// ────────────────────────────────────────────────────────────

#[test]
fn test_attachment_image_deserialization() {
    let json = r#"{"type":"image","payload":{"url":"https://cdn.example.com/photo.jpg","token":"tok123"}}"#;
    let att: Attachment = serde_json::from_str(json).unwrap();
    assert!(matches!(att, Attachment::Image { .. }));
}

#[test]
fn test_video_attachment_round_trip_preserves_video_type() {
    let original = serde_json::json!({
        "type": "video",
        "payload": {
            "url": "https://cdn.example.com/video.mp4",
            "token": "video-token",
            "future_payload_field": 7
        },
        "thumbnail": {"url": "https://cdn.example.com/thumbnail.jpg"},
        "width": 720,
        "height": 720,
        "duration": 15,
        "video_type": "video_message"
    });
    let attachment: Attachment = serde_json::from_value(original.clone()).unwrap();

    let Attachment::Video {
        payload,
        thumbnail,
        width,
        height,
        duration,
        video_type,
        ..
    } = &attachment
    else {
        panic!("video fixture should deserialize as Attachment::Video");
    };
    assert_eq!(payload.token.as_deref(), Some("video-token"));
    assert_eq!(payload.extra["future_payload_field"], 7);
    assert_eq!(
        thumbnail
            .as_ref()
            .and_then(|thumbnail| thumbnail.url.as_deref()),
        Some("https://cdn.example.com/thumbnail.jpg")
    );
    assert_eq!(*width, Some(720));
    assert_eq!(*height, Some(720));
    assert_eq!(*duration, Some(15));
    assert_eq!(video_type.as_ref(), Some(&VideoType::VideoMessage));
    assert_eq!(serde_json::to_value(attachment).unwrap(), original);
}

#[test]
fn test_media_attachments_accept_legacy_nested_metadata() {
    let video: Attachment = serde_json::from_value(serde_json::json!({
        "type": "video",
        "payload": {
            "url": "https://cdn.example.com/video.mp4",
            "token": "video-token",
            "thumbnail": {"url": "https://cdn.example.com/legacy-thumbnail.jpg"},
            "duration": 12,
            "width": 640,
            "height": 480,
            "video_type": "video"
        }
    }))
    .unwrap();
    let video_json = serde_json::to_value(video).unwrap();
    assert_eq!(video_json["duration"], 12);
    assert_eq!(video_json["width"], 640);
    assert_eq!(video_json["height"], 480);
    assert_eq!(video_json["video_type"], "video");
    assert_eq!(
        video_json["thumbnail"]["url"],
        "https://cdn.example.com/legacy-thumbnail.jpg"
    );
    assert!(video_json["payload"].get("duration").is_none());

    let audio: Attachment = serde_json::from_value(serde_json::json!({
        "type": "audio",
        "payload": {
            "token": "audio-token",
            "transcription": "Recognized speech"
        }
    }))
    .unwrap();
    let audio_json = serde_json::to_value(audio).unwrap();
    assert_eq!(audio_json["transcription"], "Recognized speech");
    assert!(audio_json["payload"].get("transcription").is_none());
}

#[test]
fn test_unknown_video_type_round_trip() {
    let payload = MediaAttachmentPayload {
        token: Some("video-token".into()),
        ..Default::default()
    };
    let attachment = Attachment::Video {
        payload,
        thumbnail: None,
        width: None,
        height: None,
        duration: None,
        video_type: Some(VideoType::Unknown("future_video".into())),
    };
    let value = serde_json::to_value(attachment).unwrap();
    let restored: Attachment = serde_json::from_value(value.clone()).unwrap();

    assert_eq!(value["video_type"], "future_video");
    assert!(matches!(
        restored,
        Attachment::Video {
            video_type: Some(VideoType::Unknown(value)),
            ..
        } if value == "future_video"
    ));
}

#[test]
fn test_attachment_flat_location_deserialization() {
    let json = r#"{"type":"location","latitude":56.98666000366211,"longitude":40.977272033691406}"#;
    let att: Attachment = serde_json::from_str(json).unwrap();

    let Attachment::Location { payload } = att else {
        panic!("flat location attachment should deserialize as Attachment::Location");
    };

    assert_eq!(payload.latitude, 56.98666000366211);
    assert_eq!(payload.longitude, 40.977272033691406);
}

#[test]
fn test_attachment_inline_keyboard_round_trip() {
    let original = NewAttachment::InlineKeyboard {
        payload: KeyboardPayload {
            buttons: vec![vec![Button::callback("Click", "click:1")]],
        },
    };
    let json = serde_json::to_string(&original).unwrap();
    assert!(json.contains("inline_keyboard"));
    assert!(json.contains("click:1"));
}

#[test]
fn test_markup_quote_deserialization() {
    let json = r#"{
        "mid": "mid_1",
        "seq": 1,
        "text": "quoted",
        "attachments": null,
        "markup": [{"type": "quote", "from": 0, "length": 6}]
    }"#;

    let body: MessageBody = serde_json::from_str(json).unwrap();
    assert!(matches!(
        body.markup.as_deref(),
        Some([MarkupElement::Quote { from: 0, length: 6 }])
    ));
}

#[test]
fn test_contact_payload_hash_and_vcf_phone_helpers() {
    let payload: crate::types::ContactPayload = serde_json::from_str(
        r#"{
            "vcf_info": "BEGIN:VCARD\nTEL;TYPE=CELL:+1 (234) 567-890\nEND:VCARD",
            "hash": "ee3d82750cc421d596d2bac3350e80c763406417768bbba9292ed95463139807",
            "max_info": {"user_id": 7, "name": "Alice"}
        }"#,
    )
    .unwrap();

    assert_eq!(payload.phones_from_vcf(), vec!["+1234567890".to_string()]);
    assert_eq!(payload.max_info.as_ref().map(|user| user.user_id), Some(7));
    assert!(payload.validate_hash("secret"));
}

#[test]
fn test_filter_attachment_kinds() {
    let mut message = make_message(42, "file");
    message.body.attachments = Some(vec![Attachment::File {
        payload: crate::types::FilePayload {
            url: None,
            token: Some("tok".into()),
            filename: Some("report.pdf".into()),
            size: Some(10),
        },
    }]);
    let update = Update::MessageCreated {
        timestamp: 0,
        message,
    };

    assert!(Filter::has_attachment().matches(&update));
    assert!(Filter::has_file().matches(&update));
    assert!(Filter::has_attachment_type(AttachmentKind::File).matches(&update));
    assert!(!Filter::has_media().matches(&update));
}

#[test]
fn test_bot_info_and_optional_command_description() {
    let bot: BotInfo = serde_json::from_str(
        r#"{
            "user_id": 7,
            "name": "Legacy Bot",
            "is_bot": true,
            "commands": [{"name":"start"}]
        }"#,
    )
    .unwrap();
    assert_eq!(bot.first_name, "Legacy Bot");
    assert_eq!(bot.commands.unwrap()[0].description, None);
}

#[test]
fn test_new_constructed_updates_and_bot_stopped_payload() {
    let request: Update = serde_json::from_str(
        r#"{
            "update_type":"message_construction_request",
            "timestamp":1000,
            "user":{"user_id":7,"first_name":"User"},
            "user_locale":"ru",
            "session_id":"session",
            "data":"payload",
            "input":{"key":"value"}
        }"#,
    )
    .unwrap();
    assert!(matches!(
        request,
        Update::MessageConstructionRequest { ref session_id, .. } if session_id == "session"
    ));

    let constructed: Update = serde_json::from_str(
        r#"{
            "update_type":"message_constructed",
            "timestamp":1001,
            "user":{"user_id":7,"first_name":"User"},
            "session_id":"session",
            "message":{
                "sender":{"user_id":7,"first_name":"User"},
                "timestamp":1001,
                "body":{"mid":"mid","seq":1,"text":"ready"}
            }
        }"#,
    )
    .unwrap();
    assert!(matches!(constructed, Update::MessageConstructed { .. }));

    let stopped: Update = serde_json::from_str(
        r#"{
            "update_type":"bot_stopped",
            "timestamp":1002,
            "chat_id":8,
            "user":{"user_id":7,"first_name":"User"},
            "payload":"reason"
        }"#,
    )
    .unwrap();
    assert!(matches!(
        stopped,
        Update::BotStopped { payload: Some(ref payload), .. } if payload == "reason"
    ));
}

#[test]
fn test_new_attachment_variants_and_validation() {
    let attachments = vec![
        NewAttachment::sticker("sticker-code"),
        NewAttachment::contact(ContactAttachmentPayload {
            name: Some("User".into()),
            contact_id: Some(7),
            ..Default::default()
        }),
        NewAttachment::location(55.75, 37.61),
        NewAttachment::share(ShareAttachmentPayload {
            url: Some("https://max.ru".into()),
            token: None,
        }),
    ];
    let body = NewMessageBody::text("attachments").with_attachments(attachments);
    assert!(body.validate().is_ok());
    let json = serde_json::to_value(body).unwrap();
    assert_eq!(json["attachments"][2]["type"], "location");
    assert_eq!(json["attachments"][2]["latitude"], 55.75);

    let invalid = NewMessageBody::text("x".repeat(4001));
    assert!(invalid.validate().is_err());
}

#[test]
fn test_keyboard_and_comment_validation() {
    let keyboard = KeyboardPayload {
        buttons: vec![vec![
            Button::link("one", "https://example.com/1"),
            Button::callback("two", "2"),
            Button::callback("three", "3"),
            Button::callback("four", "4"),
        ]],
    };
    assert!(keyboard.validate().is_err());

    let comment = NewCommentBody::text("reply").with_reply_to("comment-id");
    assert!(comment.validate().is_ok());
    let mut forward = NewCommentBody::text("forward");
    forward.link = Some(crate::types::NewMessageLink {
        r#type: crate::types::LinkType::Forward,
        mid: "comment-id".into(),
    });
    assert!(forward.validate().is_err());
}

#[test]
fn test_view_stats_permission_and_recipient_post_id() {
    let permission: ChatAdminPermission = serde_json::from_str(r#""view_stats""#).unwrap();
    assert_eq!(permission, ChatAdminPermission::ViewStats);
    let recipient: Recipient =
        serde_json::from_str(r#"{"chat_id":8,"chat_type":"channel","post_id":"post-id"}"#).unwrap();
    assert_eq!(recipient.post_id.as_deref(), Some("post-id"));
}
