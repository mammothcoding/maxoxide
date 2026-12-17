# Migrating to maxoxide 5.0

## English

### Migrating from 4.x to 5.0

Version 5.0 follows the current MAX `bot_added` event shape and requires Rust 1.88.

Update the dependency first:

```toml
maxoxide = "5"
```

#### `bot_added` user

MAX no longer includes `user` in current `bot_added` events. The field is now optional, while events in the previous format remain supported.

Before:

```rust
let user_id = match &update {
    Update::BotAdded { user, .. } => Some(user.user_id),
    _ => None,
};
```

After:

```rust
let user_id = match &update {
    Update::BotAdded { user, .. } => user.as_ref().map(|user| user.user_id),
    _ => None,
};
```

Use `Update::chat_id()` to maintain a chat registry without depending on `user`. The helper returns the `chat_id` for both the current and previous `bot_added` payloads.

#### Rust and RustCrypto

- The minimum supported Rust version is now 1.88.
- `hmac` is updated to 0.13 and `sha2` to 0.11.3. The Mini App, contact, and webhook algorithms and wire formats are unchanged.

#### Adding chat members

`Bot::add_members` is no longer deprecated because current MAX documentation and OpenAPI 0.0.34 include the endpoint again. MAX still marks it as restricted; keep handling authorization failures and inspect `failed_user_ids` and `failed_user_details` in successful responses.

### Migrating from 3.x to 4.0

Version 4.0 corrects the received-media model and is therefore source-breaking for code that names `MediaPayload` or destructures image, video, or audio attachments. The minimum supported Rust version remains 1.85.

Update the dependency first:

```toml
maxoxide = "4"
```

#### Received media

`MediaPayload` was split according to the actual MAX response shape:

- `Attachment::Image.payload` is now `PhotoAttachmentPayload`;
- `Attachment::Video.payload` is now `MediaAttachmentPayload`, while `thumbnail`, `width`, `height`, `duration`, and `video_type` are fields of the variant;
- `Attachment::Audio.payload` is now `MediaAttachmentPayload`, while `transcription` is a field of the variant;
- `VideoType` represents `video`, `video_message`, and unknown future values;
- the three media variants are non-exhaustive, so external patterns must contain `..`.

Before:

```rust
if let Attachment::Video { payload } = attachment {
    println!("duration={:?}", payload.duration);
}
```

After:

```rust
if let Attachment::Video {
    payload,
    duration,
    video_type,
    ..
} = attachment
{
    println!("token={:?}, duration={duration:?}", payload.token);
    println!("type={:?}", video_type.as_ref().map(VideoType::as_str));
}
```

The 4.0 deserializer still accepts the 3.x form with video/audio metadata nested inside `payload`. Serialization emits the canonical top-level form, and unknown nested fields are retained in `MediaAttachmentPayload::extra`.

#### Message pages

Use `get_messages_with_options` and `get_messages_by_ids_with_options` with `GetMessagesOptions` for the current `before`/`after` pagination contract. The 3.x methods remain available with their original `from`/`to` signatures, so this change is additive unless you choose to migrate.

#### Client identification

Bot API requests now send `X-Max-Client-Name`, `X-Max-Client-Version`, and `X-Max-Client-Runtime`. Override them with `BotBuilder::client_telemetry` or omit maxoxide-provided headers with `BotBuilder::disable_client_telemetry`. Signed URLs receive binary upload data without these headers.

#### Callback and notification behavior

- `AnswerCallbackBody::notification` is deprecated but remains serialized for wire compatibility. Prefer a replacement `message`.
- `NewMessageBody::notify` keeps the same type and wire representation. Its documentation now records that channels accept only `true` or omission, while `false` is intended for dialogs and groups; maxoxide does not infer the chat type locally.

### Updating from 3.0 to 3.1

Version 3.1 is source-compatible with 3.0 for normal external use. `Update` remains `#[non_exhaustive]`, and the existing `Bot::answer_callback` signature is unchanged.

- Handle `CommentCreated`, `CommentEdited`, `CommentRemoved`, and `BotAdminPermissionsChanged` when relevant. The administrator-permission event is delivered only by webhook.
- Use `answer_callback_with_options` when `disable_link_preview` is needed for a replacement callback message.
- Empty and oversized upload input now returns `MaxError::Validation` before `POST /uploads`.
- `Bot::add_members` was deprecated in 3.1 after the endpoint disappeared from the public contract. Current MAX documentation lists it as restricted, and maxoxide 5.0 removes the deprecation.
- Comments CRUD is active and no longer treated as an unavailable experimental contract.

### Migrating from 2.x to 3.0

Version 3.0 intentionally removes obsolete compatibility APIs and makes configuration failures explicit. MSRV is now Rust 1.85.

### Constructors are fallible

Before:

```rust
let bot = Bot::from_env();
let bot = Bot::new(token);
let bot = Bot::with_client(token, client);
```

After:

```rust
let bot = Bot::from_env()?;
let bot = Bot::new(token)?;
let bot = Bot::with_client(token, client)?;
```

This catches empty/invalid tokens, unsafe URLs, zero timeouts, invalid proxy settings, and TLS/client build failures before an API call.

### Structured API errors

Before:

```rust
MaxError::Api { code, message }
```

After:

```rust
MaxError::Api(ApiError {
    status,
    code,          // Option<String> MAX machine code
    message,
    raw_response,  // bounded to 4 KiB
    retry_after,
})
```

Match `error.status == 404` instead of a numeric `code` field. MAX machine codes such as `attachment.not.ready` are strings.

### Bot info and commands

- `get_me()` returns `BotInfo`.
- `BotCommand::description` is `Option<String>`.
- Use `BotCommand::new(name, description)` or `BotCommand::named(name)`.
- `set_my_commands` now uses documented `PATCH /me/commands` and returns `BotCommands`.
- The 32-command limit is validated locally.
- `edit_my_info` and `EditMyInfoBody` were removed because the current public Bot API documents command editing, not a generic bot profile PATCH.

### Removed chat list API

`Bot::get_chats` and `ChatList` were removed. MAX stopped supporting `GET /chats`. Persist `chat_id` from `bot_added`, `bot_started`, message/lifecycle updates, and remove records according to your own membership lifecycle.

### Buttons and messages

- `ButtonIntent` and all `intent` fields were removed. Official clients mark them unsupported.
- `Recipient` adds optional `post_id`; update struct literals with `post_id: None`.
- `Message::constructor` is now `Option<User>`, not arbitrary JSON.
- `NewAttachment` adds outgoing sticker, contact, location, and share variants.
- Send/edit/callback/comment methods validate text, attachment, and keyboard constraints.
- Use HTML helpers and long-message helpers for the corresponding behavior.

### Updates

Handle the new variants if matching exhaustively inside the crate version:

- `MessageConstructionRequest`
- `MessageConstructed`
- `BotStopped` now includes `payload: Option<String>`

`Update` remains `#[non_exhaustive]`; external matches already require `_`.

### Uploads

File-based helpers no longer load complete files into a `Vec<u8>`. They stream multipart data and automatically use resumable `Content-Range` chunks when MAX supplies a token. Configure progress, cancellation, timeout, chunk size, and chunk attempts with `UploadOptions`.

`upload_bytes` remains memory-backed by design.

### Dispatcher

- `start_polling()` returns `Result<()>`; propagate it with `.await?` or return it.
- `dispatch()` and `dispatch_raw()` return `Result<()>`.
- `on_error` receives `&MaxError` instead of owning the error.
- Command filters use exact first-token matching, not arbitrary string prefix matching.
- Middleware uses `Next::run(context)`.
- Typed state is registered with `with_state` and retrieved with `Context::state`.
- Polling handles Ctrl+C and supports `shutdown_handle`, bounded concurrency, and a drain timeout.

### Webhook features

The old `webhook` feature and `WebhookServer` were removed.

Choose one or both adapters:

```toml
maxoxide = { version = "3", features = ["webhook-axum"] }
# or
maxoxide = { version = "3", features = ["webhook-actix"] }
```

Create `WebhookService`, configure secret/limits once, then call `axum_adapter::router` or `actix_adapter::scope`. Server binding and TLS termination remain under application control.

### New modules

- `miniapp`: strict init data and `requestContact()` verification.
- `digital_id` behind `digital-id`: experimental partner client with separate credentials; validate the private onboarding contract before production use.
- Comments were introduced as an experimental contract in 3.0 and became active in 3.1.

## Русский

### Переход с 4.x на 5.0

Версия 5.0 следует актуальной форме события MAX `bot_added` и требует Rust 1.88.

Сначала обновите зависимость:

```toml
maxoxide = "5"
```

#### Пользователь в `bot_added`

MAX больше не передаёт `user` в актуальных событиях `bot_added`. Поле стало необязательным, при этом события в прежнем формате по-прежнему поддерживаются.

Было:

```rust
let user_id = match &update {
    Update::BotAdded { user, .. } => Some(user.user_id),
    _ => None,
};
```

Стало:

```rust
let user_id = match &update {
    Update::BotAdded { user, .. } => user.as_ref().map(|user| user.user_id),
    _ => None,
};
```

Для ведения реестра чатов без зависимости от `user` используйте `Update::chat_id()`. Вспомогательный метод возвращает `chat_id` как для актуального, так и для прежнего содержимого `bot_added`.

#### Rust и RustCrypto

- Минимальная поддерживаемая версия Rust повышена до 1.88.
- `hmac` обновлён до 0.13, а `sha2` — до 0.11.3. Алгоритмы и представление данных Mini App, контактов и webhook в протоколе не изменились.

#### Добавление участников чата

С `Bot::add_members` снята пометка об устаревании, поскольку актуальная документация MAX и OpenAPI 0.0.34 снова содержат endpoint. MAX по-прежнему указывает, что метод ограничен; продолжайте обрабатывать ошибки авторизации и проверяйте `failed_user_ids` и `failed_user_details` в успешных ответах.

### Переход с 3.x на 4.0

Версия 4.0 исправляет модель полученных медиа и поэтому несовместима на уровне исходного кода для приложений, которые называют `MediaPayload` либо разбирают варианты изображений, видео или аудио. Минимальная поддерживаемая версия Rust остаётся 1.85.

Сначала обновите зависимость:

```toml
maxoxide = "4"
```

#### Полученные медиа

`MediaPayload` разделён в соответствии с фактической формой ответа MAX:

- `Attachment::Image.payload` теперь имеет тип `PhotoAttachmentPayload`;
- `Attachment::Video.payload` теперь имеет тип `MediaAttachmentPayload`, а `thumbnail`, `width`, `height`, `duration` и `video_type` стали полями варианта;
- `Attachment::Audio.payload` теперь имеет тип `MediaAttachmentPayload`, а `transcription` стало полем варианта;
- `VideoType` представляет `video`, `video_message` и неизвестные будущие значения;
- три варианта медиа помечены `#[non_exhaustive]`, поэтому внешние шаблоны должны содержать `..`.

Было:

```rust
if let Attachment::Video { payload } = attachment {
    println!("duration={:?}", payload.duration);
}
```

Стало:

```rust
if let Attachment::Video {
    payload,
    duration,
    video_type,
    ..
} = attachment
{
    println!("token={:?}, duration={duration:?}", payload.token);
    println!("type={:?}", video_type.as_ref().map(VideoType::as_str));
}
```

Десериализация 4.0 по-прежнему принимает форму 3.x с метаданными видео и аудио внутри `payload`. Сериализация создаёт каноническую верхнеуровневую форму, а неизвестные вложенные поля сохраняются в `MediaAttachmentPayload::extra`.

#### Страницы сообщений

Для актуальной пагинации `before`/`after` используйте `get_messages_with_options` и `get_messages_by_ids_with_options` с `GetMessagesOptions`. Методы 3.x остаются доступными с прежними сигнатурами `from`/`to`, поэтому переход необязателен для существующего кода.

#### Идентификация клиента

Запросы Bot API теперь отправляют `X-Max-Client-Name`, `X-Max-Client-Version` и `X-Max-Client-Runtime`. Переопределите их через `BotBuilder::client_telemetry` или не добавляйте заголовки maxoxide через `BotBuilder::disable_client_telemetry`. На подписанные URL, принимающие двоичные данные загрузки, эти заголовки не передаются.

#### Callback и уведомления

- `AnswerCallbackBody::notification` помечено устаревшим, но по-прежнему сериализуется для совместимости с протоколом. Предпочитайте заменяющее `message`.
- Тип и представление `NewMessageBody::notify` не изменились. Документация теперь явно указывает, что каналы принимают только `true` или отсутствие поля, а `false` предназначено для диалогов и групп; maxoxide не определяет тип чата локально.

### Обновление с 3.0 до 3.1

Версия 3.1 сохраняет совместимость исходного кода с 3.0 при обычном внешнем использовании. `Update` остаётся `#[non_exhaustive]`, а сигнатура существующего `Bot::answer_callback` не изменилась.

- При необходимости обрабатывайте `CommentCreated`, `CommentEdited`, `CommentRemoved` и `BotAdminPermissionsChanged`. Событие изменения прав администратора доставляется только через webhook.
- Для `disable_link_preview` в заменяющем callback-сообщении используйте `answer_callback_with_options`.
- Пустые и превышающие лимит данные загрузки теперь возвращают `MaxError::Validation` до `POST /uploads`.
- `Bot::add_members` был помечен устаревшим в 3.1 после исчезновения endpoint из публичного контракта. Актуальная документация MAX описывает его как ограниченный, а maxoxide 5.0 снимает пометку об устаревании.
- CRUD комментариев действует и больше не считается недоступным экспериментальным контрактом.

### Переход с 2.x на 3.0

Версия 3.0 намеренно удаляет устаревшие compatibility APIs и делает ошибки конфигурации явными. MSRV повышен до Rust 1.85.

### Fallible constructors

Было:

```rust
let bot = Bot::from_env();
let bot = Bot::new(token);
let bot = Bot::with_client(token, client);
```

Стало:

```rust
let bot = Bot::from_env()?;
let bot = Bot::new(token)?;
let bot = Bot::with_client(token, client)?;
```

До API request обнаруживаются пустой/некорректный token, unsafe URL, нулевой timeout, неверный proxy и ошибки TLS/client build.

### Structured API errors

Было `MaxError::Api { code, message }`. Стало `MaxError::Api(ApiError)`, где есть HTTP `status`, строковый optional MAX `code`, `message`, ограниченный 4 КиБ `raw_response` и `retry_after`. Для 404 проверяйте `error.status`, а не старое числовое поле `code`.

### Bot info и команды

- `get_me()` возвращает `BotInfo`.
- `BotCommand::description` стал `Option<String>`; используйте `BotCommand::new` или `BotCommand::named`.
- `set_my_commands` вызывает `PATCH /me/commands`, возвращает `BotCommands` и проверяет лимит 32.
- Удалены `edit_my_info` и `EditMyInfoBody`: публичный API документирует изменение команд, а не общий PATCH профиля.

### Удалённый список чатов

Удалены `Bot::get_chats` и `ChatList`. MAX прекратил поддержку `GET /chats`. Храните `chat_id` из `bot_added`, `bot_started`, message/lifecycle updates и обновляйте собственный membership lifecycle.

### Кнопки и сообщения

- Удалены `ButtonIntent` и поля `intent`: официальные клиенты считают их неподдерживаемыми.
- В `Recipient` добавлен optional `post_id`; добавьте `post_id: None` в struct literals.
- `Message::constructor` теперь `Option<User>`, а не произвольный JSON.
- `NewAttachment` получил исходящие sticker, contact, location и share.
- Send/edit/callback/comment methods локально проверяют text, attachments и keyboard.
- Добавлены HTML и long-message helpers.

### Updates

Добавлены `MessageConstructionRequest`, `MessageConstructed`; в `BotStopped` появилось `payload: Option<String>`. `Update` остаётся `#[non_exhaustive]`.

### Upload

File helpers больше не читают файл целиком в `Vec<u8>`. Multipart отправляется stream-ом, а при token от MAX автоматически используется resumable `Content-Range`. Progress, cancellation, timeout, chunk size и attempts задаются через `UploadOptions`. `upload_bytes` по определению остаётся memory-backed.

### Dispatcher

- `start_polling()`, `dispatch()` и `dispatch_raw()` возвращают `Result<()>`.
- `on_error` получает `&MaxError`.
- Command filter сравнивает точный первый token, а не любой prefix.
- Middleware продолжает цепочку через `Next::run(context)`.
- State регистрируется `with_state` и читается `Context::state`.
- Polling обрабатывает Ctrl+C, bounded concurrency, `shutdown_handle` и drain timeout.

### Webhook features

Удалены старые feature `webhook` и `WebhookServer`. Включите `webhook-axum` и/или `webhook-actix`, создайте общий `WebhookService`, затем используйте `axum_adapter::router` или `actix_adapter::scope`. Binding server и TLS остаются под контролем приложения.

### Новые модули

- `miniapp`: строгая проверка init data и `requestContact()`.
- `digital_id` за feature `digital-id`: experimental partner client с независимыми credentials; перед production проверьте private onboarding contract.
- В 3.0 комментарии появились как экспериментальный контракт, а в 3.1 стали действующим API.
