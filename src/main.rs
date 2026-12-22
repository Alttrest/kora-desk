#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod auth;
mod backend;
mod design;
mod icons;

use std::path::PathBuf;
use std::sync::OnceLock;

use backend::{Bridge, Event as BackendEvent};
use design::{button_style, colors, panel, sidebar_row_style, Colors};
use futures::stream;
use iced::keyboard::{key, Key, Modifiers};
use iced::widget::{
    button, column, container, rich_text, row, scrollable, span, text, text_editor, text_input,
    Space,
};
use iced::{Background, Border, Color, Element, Length, Subscription, Task, Theme};
use serde_json::{json, Value};

static EVENTS: OnceLock<async_channel::Receiver<BackendEvent>> = OnceLock::new();

fn backend_events() -> impl futures::Stream<Item = Message> {
    stream::unfold(
        EVENTS.get().expect("event channel").clone(),
        |rx| async move {
            rx.recv()
                .await
                .ok()
                .map(|event| (Message::Backend(event), rx))
        },
    )
}

fn main() -> iced::Result {
    let icon = image::load_from_memory(include_bytes!("../assets-logo.png"))
        .ok()
        .and_then(|image| {
            let rgba = image
                .resize_exact(32, 32, image::imageops::FilterType::Lanczos3)
                .to_rgba8();
            iced::window::icon::from_rgba(rgba.into_raw(), 32, 32).ok()
        });
    let mut cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if cwd.to_string_lossy().contains("WindowsApps") {
        let project = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(PathBuf::from));
        if let Some(project) = project.filter(|p| p.join("Cargo.toml").is_file()) {
            cwd = project;
        } else if let Some(home) = std::env::var_os("USERPROFILE") {
            cwd = PathBuf::from(home).join("Documents");
        }
    }
    let (tx, rx) = async_channel::unbounded();
    EVENTS.set(rx).ok();
    let bridge = backend::start(tx, cwd.clone());
    iced::application(
        move || (State::new(bridge.clone(), cwd.clone()), Task::none()),
        State::update,
        State::view,
    )
    .title(State::title)
    .subscription(|_| {
        Subscription::batch([
            Subscription::run(backend_events),
            iced::window::resize_events().map(|(_, size)| Message::Resized(size.width)),
        ])
    })
    .theme(State::theme)
    .window(iced::window::Settings {
        icon,
        decorations: false,
        size: iced::Size::new(1500.0, 900.0),
        maximized: true,
        ..Default::default()
    })
    .run()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    User,
    Assistant,
    Tool,
}

struct ChatMessage {
    role: Role,
    body: String,
}

#[derive(Clone)]
struct ThreadEntry {
    id: String,
    title: String,
    cwd: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Appearance {
    Matte,
    Contrast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AccountStatus {
    Checking,
    SignedOut,
    SigningIn,
    SignedIn,
    Unavailable,
}

struct Approval {
    id: Value,
    method: String,
    detail: String,
}

struct State {
    bridge: Bridge,
    cwd: PathBuf,
    cwd_input: String,
    file_filter: String,
    thread_filter: String,
    editor: text_editor::Content,
    messages: Vec<ChatMessage>,
    status: String,
    thread_id: Option<String>,
    turn_id: Option<String>,
    init_request: u64,
    account_request: Option<u64>,
    login_request: Option<u64>,
    login_id: Option<String>,
    login_url: Option<String>,
    account_status: AccountStatus,
    account_label: String,
    model_label: String,
    models: Vec<String>,
    selected_model: Option<String>,
    models_request: Option<u64>,
    limits_request: Option<u64>,
    quota: String,
    model_picker: bool,
    efforts: std::collections::HashMap<String, Vec<String>>,
    default_efforts: std::collections::HashMap<String, String>,
    effort: Option<String>,
    effort_picker: bool,
    quota_details: Option<String>,
    quota_limits: Value,
    quota_open: bool,
    diagnostics: Vec<String>,
    diagnostics_open: bool,
    files: Vec<PathBuf>,
    selected_file: Option<usize>,
    open_tabs: Vec<usize>,
    expanded_folders: std::collections::HashSet<PathBuf>,
    file_preview: String,
    file_editor: Option<text_editor::Content>,
    file_dirty: bool,
    file_editing: bool,
    file_error: Option<String>,
    files_open: bool,
    tree_open: bool,
    window_width: f32,
    threads: Vec<ThreadEntry>,
    threads_request: Option<u64>,
    read_request: Option<u64>,
    resume_request: Option<u64>,
    pending_resume_id: Option<String>,
    active_history_id: Option<String>,
    read_only: bool,
    thread_request: Option<u64>,
    turn_request: Option<u64>,
    queued_prompt: Option<String>,
    busy: bool,
    approval: Option<Approval>,
    appearance: Appearance,
    sidebar_open: bool,
    open_menu: Option<&'static str>,
    expanded_projects: std::collections::HashSet<String>,
    sidebar_settings: bool,
}

#[derive(Debug, Clone)]
enum Message {
    Edit(text_editor::Action),
    Send,
    Stop,
    Backend(BackendEvent),
    Approve(&'static str),
    ToggleAppearance,
    ToggleSidebar,
    DragWindow,
    MinimizeWindow,
    MaximizeWindow,
    CloseWindow,
    ToggleProject(String),
    SidebarSettings,
    Menu(&'static str),
    ToggleModels,
    SelectModel(String),
    RefreshLimits,
    ToggleEffort,
    SelectEffort(String),
    SetEffort(u32),
    ToggleQuota,
    CwdChanged(String),
    FileFilterChanged(String),
    ThreadFilterChanged(String),
    UseCwd,
    Copy(usize),
    Login,
    OpenLogin,
    RetryAccount,
    ToggleDiagnostics,
    ToggleFiles,
    ToggleTree,
    SelectFile(usize),
    CloseFileTab(usize),
    NewFileTab,
    ToggleFolder(PathBuf),
    EditSelectedFile,
    EditFile(text_editor::Action),
    SaveFile,
    CloseEditor,
    NewThread,
    SelectThread(usize),
    ContinueThread,
    Resized(f32),
}

impl State {
    fn new(bridge: Bridge, cwd: PathBuf) -> Self {
        let init_request = bridge.request(
            "initialize",
            json!({
                "clientInfo": {"name":"kora-desk", "title":"Kora Desk", "version":"0.4.1"},
                "capabilities": {"experimentalApi": false}
            }),
        );
        let files = list_files(&cwd);
        let selected_file = find_default_file(&files);
        let file_preview = selected_file
            .map(|index| read_preview(&files[index]))
            .unwrap_or_default();
        Self {
            bridge,
            cwd_input: cwd.display().to_string(),
            file_filter: String::new(),
            thread_filter: String::new(),
            cwd,
            editor: text_editor::Content::new(),
            messages: vec![],
            status: "Codex bağlantısı kuruluyor…".into(),
            thread_id: None,
            turn_id: None,
            init_request,
            account_request: None,
            login_request: None,
            login_id: None,
            login_url: None,
            account_status: AccountStatus::Checking,
            account_label: String::new(),
            model_label: String::new(),
            diagnostics: vec![],
            diagnostics_open: false,
            models: vec![],
            selected_model: None,
            models_request: None,
            limits_request: None,
            quota: "Kota bilinmiyor".into(),
            model_picker: false,
            efforts: Default::default(),
            default_efforts: Default::default(),
            effort: None,
            effort_picker: false,
            quota_details: None,
            quota_limits: Value::Null,
            quota_open: false,
            expanded_folders: files.iter().filter(|p| p.is_dir()).cloned().collect(),
            files,
            selected_file,
            open_tabs: selected_file.into_iter().collect(),
            file_preview,
            file_editor: None,
            file_dirty: false,
            file_editing: false,
            file_error: None,
            files_open: true,
            tree_open: true,
            window_width: 1500.0,
            threads: vec![],
            threads_request: None,
            read_request: None,
            resume_request: None,
            pending_resume_id: None,
            active_history_id: None,
            read_only: false,
            thread_request: None,
            turn_request: None,
            queued_prompt: None,
            busy: false,
            approval: None,
            appearance: Appearance::Matte,
            sidebar_open: true,
            open_menu: None,
            expanded_projects: Default::default(),
            sidebar_settings: false,
        }
    }

    fn title(&self) -> String {
        "Kora Desk".into()
    }

    fn theme(&self) -> Theme {
        if self.appearance == Appearance::Matte {
            Theme::Light
        } else {
            Theme::Dark
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        if !matches!(
            message,
            Message::Menu(_) | Message::Backend(_) | Message::Resized(_)
        ) {
            self.open_menu = None;
        }
        match message {
            Message::ToggleModels => {
                self.model_picker = !self.model_picker;
            }
            Message::SelectModel(model) => {
                self.effort = self.default_efforts.get(&model).cloned();
                self.selected_model = Some(model);
                self.model_picker = false;
            }
            Message::ToggleEffort => {
                self.effort_picker = !self.effort_picker;
                self.model_picker = false;
            }
            Message::SetEffort(index) => {
                let model = self.selected_model.as_deref().unwrap_or(&self.model_label);
                if let Some(value) = self
                    .efforts
                    .get(model)
                    .and_then(|values| values.get(index as usize))
                {
                    self.effort = Some(value.clone());
                }
            }
            Message::SelectEffort(effort) => {
                self.effort = Some(effort);
                self.effort_picker = false;
            }
            Message::ToggleQuota => self.quota_open = !self.quota_open,
            Message::RefreshLimits => {
                self.limits_request =
                    Some(self.bridge.request("account/rateLimits/read", json!({})));
            }
            Message::Menu(name) => {
                self.open_menu = if self.open_menu == Some(name) {
                    None
                } else {
                    Some(name)
                }
            }
            Message::ToggleProject(path) => {
                if !self.expanded_projects.remove(&path) {
                    self.expanded_projects.insert(path);
                }
            }
            Message::SidebarSettings => self.sidebar_settings = !self.sidebar_settings,
            Message::Edit(action) => self.editor.perform(action),
            Message::Send => self.send(),
            Message::Stop => {
                if let (Some(thread_id), Some(turn_id)) = (&self.thread_id, &self.turn_id) {
                    self.bridge.request(
                        "turn/interrupt",
                        json!({"threadId":thread_id,"turnId":turn_id}),
                    );
                    self.status = "Tur durduruluyor…".into();
                }
            }
            Message::Backend(event) => self.on_backend(event),
            Message::Approve(decision) => {
                if let Some(approval) = self.approval.take() {
                    self.bridge.reply(approval.id, json!({"decision":decision}));
                    self.status = format!("Onay yanıtı: {decision}");
                }
            }
            Message::ToggleAppearance => {
                self.appearance = if self.appearance == Appearance::Matte {
                    Appearance::Contrast
                } else {
                    Appearance::Matte
                };
            }
            Message::ToggleSidebar => self.sidebar_open = !self.sidebar_open,
            Message::DragWindow => return iced::window::oldest().and_then(iced::window::drag),
            Message::MinimizeWindow => {
                return iced::window::oldest().and_then(|id| iced::window::minimize(id, true))
            }
            Message::MaximizeWindow => {
                return iced::window::oldest().and_then(|id| {
                    iced::window::is_maximized(id).then(move |yes| iced::window::maximize(id, !yes))
                })
            }
            Message::CloseWindow => return iced::window::oldest().and_then(iced::window::close),
            Message::CwdChanged(value) => self.cwd_input = value,
            Message::FileFilterChanged(value) => self.file_filter = value,
            Message::ThreadFilterChanged(value) => self.thread_filter = value,
            Message::UseCwd => {
                if self.file_dirty {
                    self.file_error = Some("Önce dosyayı kaydedin.".into());
                    return Task::none();
                }
                let path = PathBuf::from(self.cwd_input.trim());
                if path.is_dir() && !self.busy {
                    self.cwd = path;
                    self.files = list_files(&self.cwd);
                    self.expanded_folders =
                        self.files.iter().filter(|p| p.is_dir()).cloned().collect();
                    self.selected_file = find_default_file(&self.files);
                    self.open_tabs = self.selected_file.into_iter().collect();
                    self.load_selected_file();
                    self.thread_id = None;
                    self.active_history_id = None;
                    self.read_only = false;
                    self.messages.clear();
                    self.thread_request = Some(
                        self.bridge
                            .request("thread/start", json!({"cwd":self.cwd.to_string_lossy()})),
                    );
                    self.status = "Yeni çalışma dizininde oturum açılıyor…".into();
                } else {
                    self.status = "Dizin bulunamadı veya etkin tur sürüyor".into();
                }
            }
            Message::Copy(index) => {
                if let Some(message) = self.messages.get(index) {
                    return iced::clipboard::write(message.body.clone());
                }
            }
            Message::Login => {
                if self.account_status == AccountStatus::SignedOut {
                    self.account_status = AccountStatus::SigningIn;
                    self.status = "Giriş sayfası hazırlanıyor…".into();
                    self.login_request = Some(
                        self.bridge
                            .request("account/login/start", json!({"type":"chatgpt"})),
                    );
                }
            }
            Message::OpenLogin => {
                if let Some(url) = &self.login_url {
                    if let Err(error) = auth::open_login_url(url) {
                        self.status = error;
                    }
                }
            }
            Message::RetryAccount => self.refresh_account(),
            Message::ToggleDiagnostics => self.diagnostics_open = !self.diagnostics_open,
            Message::ToggleFiles => self.files_open = !self.files_open,
            Message::ToggleTree => self.tree_open = !self.tree_open,
            Message::SelectFile(index) => {
                if self.file_dirty {
                    self.file_error =
                        Some("Önce dosyayı kaydedin veya düzenlemeyi kapatın.".into());
                    return Task::none();
                }
                self.selected_file = Some(index);
                if self.files.get(index).is_some_and(|p| p.is_file())
                    && !self.open_tabs.contains(&index)
                {
                    self.open_tabs.push(index);
                }
                self.load_selected_file();
            }
            Message::CloseFileTab(index) => {
                if self.file_dirty {
                    self.file_error = Some("Önce dosyayı kaydedin.".into());
                    return Task::none();
                }
                self.open_tabs.retain(|i| *i != index);
                if self.selected_file == Some(index) {
                    self.selected_file = self.open_tabs.last().copied();
                    self.load_selected_file();
                }
            }
            Message::NewFileTab => {
                if self.file_dirty {
                    self.file_error = Some("Önce dosyayı kaydedin.".into());
                    return Task::none();
                }
                if let Some(index) = self
                    .files
                    .iter()
                    .enumerate()
                    .find(|(i, p)| p.is_file() && !self.open_tabs.contains(i))
                    .map(|(i, _)| i)
                {
                    self.open_tabs.push(index);
                    self.selected_file = Some(index);
                    self.load_selected_file();
                }
            }
            Message::ToggleFolder(path) => {
                if !self.expanded_folders.remove(&path) {
                    self.expanded_folders.insert(path);
                }
            }
            Message::EditSelectedFile => {
                if let Some(path) = self.selected_file.and_then(|i| self.files.get(i)) {
                    match std::fs::metadata(path) {
                        Ok(meta) if meta.is_file() && meta.len() <= 1024 * 1024 => {
                            match std::fs::read_to_string(path) {
                                Ok(contents) => {
                                    self.file_editor =
                                        Some(text_editor::Content::with_text(&contents));
                                    self.file_editing = true;
                                    self.file_dirty = false;
                                    self.file_error = None;
                                }
                                Err(_) => {
                                    self.file_error =
                                        Some("Bu dosya UTF-8 metni olarak düzenlenemiyor.".into())
                                }
                            }
                        }
                        _ => {
                            self.file_error =
                                Some("Düzenleme için dosya çok büyük veya uygun değil.".into())
                        }
                    }
                }
            }
            Message::EditFile(action) => {
                let changed = matches!(action, text_editor::Action::Edit(_));
                if let Some(content) = &mut self.file_editor {
                    content.perform(action);
                }
                if changed {
                    self.file_dirty = true;
                }
            }
            Message::SaveFile => self.save_file(),
            Message::CloseEditor => {
                if self.file_dirty {
                    self.file_error =
                        Some("Kaydedilmemiş değişiklikler var. Önce kaydedin.".into());
                } else {
                    self.file_editing = false;
                    self.file_editor = None;
                    self.file_error = None;
                }
            }
            Message::NewThread => {
                if self.file_dirty {
                    self.file_error = Some("Önce dosyayı kaydedin.".into());
                } else {
                    self.begin_new_thread();
                }
            }
            Message::SelectThread(index) => {
                if self.file_dirty {
                    self.file_error = Some("Önce dosyayı kaydedin.".into());
                    return Task::none();
                }
                if !self.busy {
                    if let Some(thread) = self.threads.get(index) {
                        let id = thread.id.clone();
                        self.active_history_id = Some(id.clone());
                        self.thread_id = None;
                        self.read_only = true;
                        self.messages.clear();
                        self.read_request = Some(
                            self.bridge
                                .request("thread/read", json!({"threadId":id,"includeTurns":true})),
                        );
                        self.status = "Konuşma yükleniyor…".into();
                    }
                }
            }
            Message::ContinueThread => {
                if self.read_only {
                    if let Some(id) = &self.active_history_id {
                        self.pending_resume_id = Some(id.clone());
                        self.resume_request =
                            Some(self.bridge.request("thread/resume", json!({"threadId":id})));
                        self.status = "Konuşmaya bağlanılıyor…".into();
                    }
                }
            }
            Message::Resized(width) => self.window_width = width,
        }
        Task::none()
    }

    fn send(&mut self) {
        let prompt = self.editor.text().trim().to_string();
        if prompt.is_empty()
            || self.busy
            || self.read_only
            || self.account_status != AccountStatus::SignedIn
        {
            return;
        }
        self.editor = text_editor::Content::new();
        self.messages.push(ChatMessage {
            role: Role::User,
            body: prompt.clone(),
        });
        self.messages.push(ChatMessage {
            role: Role::Assistant,
            body: String::new(),
        });
        self.busy = true;
        self.status = "Yanıt bekleniyor…".into();
        if let Some(thread_id) = &self.thread_id {
            self.turn_request = Some(self.bridge.request("turn/start", json!({
                "threadId":thread_id, "model":self.selected_model, "effort":self.effort, "input":[{"type":"text","text":prompt}]
            })));
        } else {
            self.queued_prompt = Some(prompt);
            if self.thread_request.is_none() {
                self.begin_new_thread();
            }
        }
    }

    fn begin_new_thread(&mut self) {
        if self.busy && self.queued_prompt.is_none() {
            return;
        }
        if self.thread_request.is_some() {
            return;
        }
        self.thread_id = None;
        self.turn_id = None;
        self.active_history_id = None;
        self.read_only = false;
        if self.queued_prompt.is_none() {
            self.messages.clear();
        }
        self.thread_request = Some(
            self.bridge
                .request("thread/start", json!({"cwd":self.cwd.to_string_lossy()})),
        );
        self.status = "Yeni konuşma açılıyor…".into();
    }

    fn load_selected_file(&mut self) {
        self.file_preview = self
            .selected_file
            .and_then(|i| self.files.get(i))
            .map(read_preview)
            .unwrap_or_default();
        self.file_editor = None;
        self.file_editing = false;
        self.file_dirty = false;
        self.file_error = None;
    }

    fn save_file(&mut self) {
        let Some(path) = self.selected_file.and_then(|i| self.files.get(i)) else {
            return;
        };
        let Some(editor) = &self.file_editor else {
            return;
        };
        match std::fs::write(path, editor.text()) {
            Ok(()) => {
                self.file_preview = editor.text();
                self.file_dirty = false;
                self.file_error = None;
            }
            Err(error) => self.file_error = Some(format!("Kaydedilemedi: {error}")),
        }
    }

    fn on_backend(&mut self, event: BackendEvent) {
        match event {
            BackendEvent::Error(error) => {
                self.status = format!("Bağlantı hatası: {error}");
                self.account_status = AccountStatus::Unavailable;
            }
            BackendEvent::Diagnostic(message) => {
                if !self.diagnostics.contains(&message) {
                    self.diagnostics.push(message);
                }
            }
            BackendEvent::Closed => {
                self.status = "Codex bağlantısı kapandı".into();
                self.busy = false;
                self.account_status = AccountStatus::Unavailable;
            }
            BackendEvent::Json(value) => self.on_json(value),
        }
    }

    fn on_json(&mut self, value: Value) {
        let method = value.get("method").and_then(Value::as_str);
        if let Some(method) = method {
            if value.get("id").is_some() && method.ends_with("requestApproval") {
                let params = &value["params"];
                let detail = params
                    .get("command")
                    .and_then(Value::as_str)
                    .or_else(|| params.get("reason").and_then(Value::as_str))
                    .unwrap_or("Codex işlem için onay istiyor.");
                self.approval = Some(Approval {
                    id: value["id"].clone(),
                    method: method.into(),
                    detail: detail.into(),
                });
                self.status = "Onay bekleniyor".into();
                return;
            }
        }
        if let Some(id) = value.get("id").and_then(Value::as_u64) {
            if let Some(error) = value.get("error") {
                if Some(id) == self.login_request {
                    self.account_status = AccountStatus::SignedOut;
                    self.status = "Giriş başlatılamadı. Yeniden deneyin.".into();
                } else if Some(id) == self.account_request {
                    self.account_status = AccountStatus::SignedOut;
                    self.status = "Giriş durumu okunamadı. Tekrar deneyin.".into();
                } else if Some(id) == self.resume_request {
                    self.resume_request = None;
                    self.pending_resume_id = None;
                    self.status = "Konuşma başka bir istemcide açık; salt okunur.".into();
                    self.read_only = true;
                } else if Some(id) == self.read_request {
                    self.read_request = None;
                    self.status = "Konuşma geçmişi yüklenemedi.".into();
                } else if Some(id) == self.threads_request {
                    self.threads_request = None;
                    self.begin_new_thread();
                } else {
                    let detail = error
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("Bilinmeyen hata");
                    self.status = format!(
                        "İstek başarısız: {}",
                        detail.chars().take(100).collect::<String>()
                    );
                }
                self.busy = false;
                return;
            }
            if id == self.init_request {
                self.bridge.notify("initialized");
                self.refresh_account();
            } else if Some(id) == self.account_request {
                let account = value.pointer("/result/account");
                if let Some(account) = account.filter(|v| !v.is_null()) {
                    self.account_status = AccountStatus::SignedIn;
                    self.account_label = account
                        .get("email")
                        .and_then(Value::as_str)
                        .unwrap_or("ChatGPT hesabı")
                        .to_string();
                    self.status = "Hazır".into();
                    self.models_request =
                        Some(self.bridge.request("model/list", json!({"limit":100})));
                    self.limits_request =
                        Some(self.bridge.request("account/rateLimits/read", json!({})));
                    if self.threads_request.is_none() && self.threads.is_empty() {
                        self.threads_request =
                            Some(self.bridge.request("thread/list", json!({"limit":80})));
                    }
                } else {
                    self.account_status = AccountStatus::SignedOut;
                    self.status = "Giriş gerekiyor".into();
                }
            } else if Some(id) == self.login_request {
                if self.account_status != AccountStatus::SigningIn {
                    return;
                }
                self.login_id = value
                    .pointer("/result/loginId")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                self.login_url = value
                    .pointer("/result/authUrl")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                if let Some(url) = &self.login_url {
                    match auth::open_login_url(url) {
                        Ok(()) => self.status = "Tarayıcıda girişi tamamlayın…".into(),
                        Err(error) => self.status = error,
                    }
                } else {
                    self.account_status = AccountStatus::SignedOut;
                    self.status = "Giriş bağlantısı alınamadı".into();
                }
            } else if Some(id) == self.models_request {
                self.models_request = None;
                if let Some(rows) = value.pointer("/result/data").and_then(Value::as_array) {
                    self.models = rows
                        .iter()
                        .filter(|r| r.get("hidden").and_then(Value::as_bool) != Some(true))
                        .filter_map(|r| r.get("model").and_then(Value::as_str).map(str::to_owned))
                        .collect();
                    for r in rows {
                        if let Some(model) = r.get("model").and_then(Value::as_str) {
                            let efforts = r
                                .get("supportedReasoningEfforts")
                                .and_then(Value::as_array)
                                .into_iter()
                                .flatten()
                                .filter_map(|e| {
                                    e.get("reasoningEffort")
                                        .and_then(Value::as_str)
                                        .map(str::to_owned)
                                })
                                .collect();
                            self.efforts.insert(model.to_owned(), efforts);
                            if let Some(default) =
                                r.get("defaultReasoningEffort").and_then(Value::as_str)
                            {
                                self.default_efforts
                                    .insert(model.to_owned(), default.to_owned());
                            }
                        }
                    }
                    if self.effort.is_none() {
                        self.effort = self.default_efforts.get(&self.model_label).cloned();
                    }
                }
            } else if Some(id) == self.limits_request {
                self.limits_request = None;
                self.quota = quota_label(&value["result"]["rateLimits"]);
                self.quota_details = Some(quota_details(&value["result"]["rateLimits"]));
                self.quota_limits = value["result"]["rateLimits"].clone();
            } else if Some(id) == self.thread_request {
                self.thread_id = value
                    .pointer("/result/thread/id")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                self.model_label = value
                    .pointer("/result/model")
                    .and_then(Value::as_str)
                    .unwrap_or("Model")
                    .to_string();
                if self.effort.is_none() {
                    self.effort = self.default_efforts.get(&self.model_label).cloned();
                }
                self.thread_request = None;
                self.status = if self.thread_id.is_some() {
                    "Hazır".into()
                } else {
                    "Oturum kimliği alınamadı".into()
                };
                if let Some(thread) = value.pointer("/result/thread").and_then(thread_entry) {
                    self.threads.insert(0, thread);
                }
                if let (Some(prompt), Some(thread_id)) =
                    (self.queued_prompt.take(), &self.thread_id)
                {
                    self.turn_request = Some(self.bridge.request("turn/start", json!({
                        "threadId":thread_id, "model":self.selected_model, "effort":self.effort, "input":[{"type":"text","text":prompt}]
                    })));
                }
            } else if Some(id) == self.turn_request {
                self.turn_id = value
                    .pointer("/result/turn/id")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
            } else if Some(id) == self.threads_request {
                self.threads = value
                    .pointer("/result/data")
                    .and_then(Value::as_array)
                    .map(|rows| rows.iter().filter_map(thread_entry).collect())
                    .unwrap_or_default();
                self.threads_request = None;
                if self.thread_id.is_none() {
                    self.begin_new_thread();
                }
            } else if Some(id) == self.resume_request {
                self.thread_id = value
                    .pointer("/result/thread/id")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .or_else(|| self.pending_resume_id.take());
                self.model_label = value
                    .pointer("/result/model")
                    .and_then(Value::as_str)
                    .unwrap_or("Model")
                    .to_string();
                let loaded = value
                    .pointer("/result/thread")
                    .map(messages_from_thread)
                    .unwrap_or_default();
                if !loaded.is_empty() {
                    self.messages = loaded;
                }
                if let Some(path) = value.pointer("/result/cwd").and_then(Value::as_str) {
                    let path = PathBuf::from(path);
                    if path.is_dir() {
                        self.cwd = path;
                        self.cwd_input = self.cwd.display().to_string();
                        self.files = list_files(&self.cwd);
                        self.expanded_folders =
                            self.files.iter().filter(|p| p.is_dir()).cloned().collect();
                        self.selected_file = find_default_file(&self.files);
                        self.open_tabs = self.selected_file.into_iter().collect();
                        self.load_selected_file();
                    }
                }
                self.resume_request = None;
                self.read_only = false;
                self.status = "Hazır".into();
            } else if Some(id) == self.read_request {
                self.messages = value
                    .pointer("/result/thread")
                    .map(messages_from_thread)
                    .unwrap_or_default();
                if let Some(path) = value.pointer("/result/thread/cwd").and_then(Value::as_str) {
                    let path = PathBuf::from(path);
                    if path.is_dir() {
                        self.cwd = path;
                        self.cwd_input = self.cwd.display().to_string();
                        self.files = list_files(&self.cwd);
                        self.expanded_folders =
                            self.files.iter().filter(|p| p.is_dir()).cloned().collect();
                        self.selected_file = find_default_file(&self.files);
                        self.open_tabs = self.selected_file.into_iter().collect();
                        self.load_selected_file();
                    }
                }
                self.read_request = None;
                self.status = "Salt okunur · Devam etmek için bağlanın".into();
            }
            return;
        }
        let Some(method) = value.get("method").and_then(Value::as_str) else {
            return;
        };
        let params = &value["params"];
        match method {
            "account/rateLimits/updated" => {
                if let Some(limits) = params.get("rateLimits") {
                    self.quota = quota_label(limits);
                    self.quota_details = Some(quota_details(limits));
                    self.quota_limits = limits.clone();
                }
            }
            "account/login/completed" => {
                let matches_attempt = self.login_id.as_deref()
                    == params.get("loginId").and_then(Value::as_str)
                    || self.login_id.is_none();
                if matches_attempt {
                    if params.get("success").and_then(Value::as_bool) == Some(true) {
                        self.login_id = None;
                        self.login_url = None;
                        self.refresh_account();
                    } else {
                        self.account_status = AccountStatus::SignedOut;
                        self.status = "Giriş tamamlanamadı. Yeniden deneyin.".into();
                    }
                }
            }
            "account/updated" => {
                if self.account_status == AccountStatus::SignedIn {
                    self.account_request = Some(
                        self.bridge
                            .request("account/read", json!({"refreshToken":false})),
                    );
                }
            }
            "turn/started" => {
                self.turn_id = params
                    .pointer("/turn/id")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                self.status = "Codex çalışıyor…".into();
            }
            "item/agentMessage/delta" => {
                if let Some(delta) = params.get("delta").and_then(Value::as_str) {
                    if let Some(last) = self
                        .messages
                        .iter_mut()
                        .rev()
                        .find(|m| m.role == Role::Assistant)
                    {
                        last.body.push_str(delta);
                    }
                }
            }
            "turn/completed" => {
                self.busy = false;
                self.turn_id = None;
                self.status = "Hazır".into();
            }
            "error" => self.status = format!("Codex: {}", params),
            _ => {}
        }
    }

    fn refresh_account(&mut self) {
        self.account_status = AccountStatus::Checking;
        self.status = "Giriş durumu kontrol ediliyor…".into();
        self.account_request = Some(
            self.bridge
                .request("account/read", json!({"refreshToken":false})),
        );
    }

    fn view(&self) -> Element<'_, Message> {
        let c = colors(self.appearance == Appearance::Contrast);
        if self.account_status != AccountStatus::SignedIn {
            let action: Element<'_, Message> = match self.account_status {
                AccountStatus::SignedOut => column![
                    button("ChatGPT ile giriş yap")
                        .on_press(Message::Login)
                        .style(move |_, s| button_style(c, true, s)),
                    button("Durumu yeniden kontrol et")
                        .on_press(Message::RetryAccount)
                        .style(move |_, s| button_style(c, false, s)),
                ]
                .spacing(10)
                .into(),
                AccountStatus::SigningIn => column![
                    text("Girişi tarayıcıda tamamlayın.").size(14).color(c.text),
                    if self.login_url.is_some() {
                        button("Giriş sayfasını yeniden aç")
                            .on_press(Message::OpenLogin)
                            .style(move |_, s| button_style(c, false, s))
                    } else {
                        button("Giriş bağlantısı bekleniyor…")
                    },
                ]
                .spacing(10)
                .into(),
                AccountStatus::Unavailable => {
                    text("Codex bağlantısı kapandı. Uygulamayı yeniden açın.")
                        .size(14)
                        .color(c.muted)
                        .into()
                }
                _ => text("Giriş durumu kontrol ediliyor…")
                    .size(14)
                    .color(c.muted)
                    .into(),
            };
            let card = container(
                column![
                    text("Kora Desk").size(30).color(c.text),
                    text("Codex hesabınızla devam edin").size(16).color(c.muted),
                    Space::new().height(16),
                    action,
                    Space::new().height(16),
                    text(&self.status).size(13).color(c.muted),
                ]
                .spacing(12),
            )
            .width(440)
            .padding(32)
            .style(move |_| panel(c.surface, c.border, 16.0));
            return container(card)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style::default().background(c.background))
                .into();
        }
        let sidebar_width = if self.window_width >= 1100.0 {
            268.0
        } else {
            205.0
        };
        let mut thread_list = column![].spacing(3);
        let mut projects = std::collections::BTreeMap::<String, Vec<usize>>::new();
        for (index, thread) in self.threads.iter().enumerate() {
            projects.entry(thread.cwd.clone()).or_default().push(index);
        }
        for (path, indices) in projects.iter().take(12) {
            let name = PathBuf::from(path)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let expanded = self.expanded_projects.contains(path);
            thread_list = thread_list.push(
                button(
                    row![
                        icons::icon("folder"),
                        text(if name.is_empty() {
                            "Diğer".to_string()
                        } else {
                            name.clone()
                        })
                        .size(13),
                        Space::new().width(Length::Fill),
                        icons::icon("chevron")
                    ]
                    .spacing(7),
                )
                .on_press(Message::ToggleProject(path.clone()))
                .width(Length::Fill)
                .style(move |_, s| sidebar_row_style(c, false, s)),
            );
            if expanded {
                for &index in indices {
                    thread_list = thread_list.push(
                        button(text(format!("    {}", self.threads[index].title)).size(12))
                            .on_press(Message::SelectThread(index))
                            .width(Length::Fill)
                            .style(move |_, s| sidebar_row_style(c, false, s)),
                    );
                }
            }
        }
        thread_list = thread_list
            .push(container(text("Yakın zamanlılar").size(12).color(c.muted)).padding([20, 8]));
        for (index, thread) in self.threads.iter().enumerate().take(30) {
            if !self.thread_filter.is_empty()
                && !thread
                    .title
                    .to_lowercase()
                    .contains(&self.thread_filter.to_lowercase())
            {
                continue;
            }
            let active = self.thread_id.as_deref() == Some(thread.id.as_str())
                || self.active_history_id.as_deref() == Some(thread.id.as_str());
            thread_list = thread_list.push(
                button(text(&thread.title).size(13))
                    .on_press(Message::SelectThread(index))
                    .width(Length::Fill)
                    .style(move |_, s| sidebar_row_style(c, active, s)),
            );
        }
        let sidebar: Element<'_, _> = if self.sidebar_open {
            container(
                column![
                    row![
                        text("Codex ⌄").size(16).color(c.text),
                        Space::new().width(Length::Fill),
                        button(icons::icon("search"))
                            .on_press(Message::SidebarSettings)
                            .style(move |_, s| design::icon_style(c, s)),
                        button(icons::icon("plus"))
                            .on_press(Message::SidebarSettings)
                            .style(move |_, s| design::icon_style(c, s))
                    ]
                    .align_y(iced::Alignment::Center),
                    Space::new().height(8),
                    button(row![icons::icon("compose"), text("Yeni sohbet").size(13)].spacing(10))
                        .on_press(Message::NewThread)
                        .width(Length::Fill)
                        .style(move |_, s| sidebar_row_style(c, false, s)),
                    button(row![icons::icon("bolt"), text("Çalışma alanı").size(13)].spacing(10))
                        .on_press(Message::SidebarSettings)
                        .width(Length::Fill)
                        .style(move |_, s| sidebar_row_style(c, false, s)),
                    Space::new().height(6),
                    scrollable(thread_list)
                        .height(Length::Fill)
                        .style(design::scroll_style)
                        .direction(scrollable::Direction::Vertical(
                            scrollable::Scrollbar::new().width(5).scroller_width(5)
                        )),
                    if self.sidebar_settings {
                        Element::from(
                            text_input("Sohbet ara", &self.thread_filter)
                                .on_input(Message::ThreadFilterChanged)
                                .padding(7),
                        )
                    } else {
                        Element::from(Space::new().height(0))
                    },
                    if self.sidebar_settings {
                        Element::from(
                            column![
                                text_input("Çalışma dizini", &self.cwd_input)
                                    .on_input(Message::CwdChanged)
                                    .padding(8),
                                button("Dizini kullan").on_press(Message::UseCwd),
                                button("Tanılama").on_press(Message::ToggleDiagnostics),
                                button("Temayı değiştir").on_press(Message::ToggleAppearance),
                            ]
                            .spacing(5),
                        )
                    } else {
                        Element::from(Space::new().height(0))
                    },
                    if self.diagnostics_open {
                        text(self.diagnostics.join("\n")).size(12).color(c.muted)
                    } else {
                        text("").size(1)
                    },
                    row![
                        button(
                            text(format!(
                                "●  {}",
                                self.account_label.split('@').next().unwrap_or("Hesap")
                            ))
                            .size(12)
                        )
                        .on_press(Message::SidebarSettings)
                        .style(move |_, s| sidebar_row_style(c, false, s)),
                        Space::new().width(Length::Fill),
                        iced::widget::tooltip(
                            button(icons::icon("clock"))
                                .on_press(Message::ToggleQuota)
                                .style(move |_, s| design::icon_style(c, s)),
                            quota_card(&self.quota_limits, c),
                            iced::widget::tooltip::Position::Top
                        )
                    ],
                    if self.quota_open {
                        quota_card(&self.quota_limits, c)
                    } else {
                        Element::from(Space::new().height(0))
                    },
                ]
                .spacing(5)
                .padding([14, 14]),
            )
            .width(sidebar_width)
            .height(Length::Fill)
            .style(move |_| container::Style::default().background(c.background))
            .into()
        } else {
            container(column![button(icons::icon("sidebar"))
                .on_press(Message::ToggleSidebar)
                .style(move |_, s| design::icon_style(c, s))])
            .width(56)
            .height(Length::Fill)
            .padding(10)
            .into()
        };

        let active_title = self
            .threads
            .iter()
            .find(|t| {
                self.thread_id.as_deref() == Some(t.id.as_str())
                    || self.active_history_id.as_deref() == Some(t.id.as_str())
            })
            .map(|t| t.title.as_str())
            .unwrap_or("Yeni sohbet");
        let top = container(
            row![
                text(format!("{active_title} ⌄")).size(13).color(c.text),
                Space::new().width(Length::Fill),
                button(icons::icon("share"))
                    .on_press(Message::Copy(0))
                    .style(move |_, s| design::icon_style(c, s)),
                button(icons::icon("sidebar"))
                    .on_press(Message::ToggleFiles)
                    .style(move |_, s| design::icon_style(c, s)),
            ]
            .align_y(iced::Alignment::Center)
            .spacing(8),
        )
        .width(Length::Fill)
        .height(42)
        .padding([5, 16])
        .style(move |_| container::Style::default().background(c.surface));

        let mut transcript = column![].spacing(22).width(Length::Fill);
        for (index, item) in self.messages.iter().enumerate() {
            let body = if item.body.is_empty() {
                "…"
            } else {
                item.body.as_str()
            };
            let message: Element<'_, Message> = match item.role {
                Role::User => row![
                    Space::new().width(Length::Fill),
                    container(text(body).size(14).color(c.text))
                        .max_width(440)
                        .padding([13, 19])
                        .style(move |_| container::Style::default()
                            .background(c.bubble)
                            .border(Border::default().rounded(14.0)))
                ]
                .into(),
                Role::Assistant => container(
                    column![
                        text(body).size(13).color(c.text),
                        button(icons::icon("copy"))
                            .on_press(Message::Copy(index))
                            .style(move |_, s| design::icon_style(c, s)),
                    ]
                    .spacing(5),
                )
                .padding([4, 8])
                .width(Length::Fill)
                .into(),
                Role::Tool => container(
                    column![
                        text("Shell").size(11).color(c.muted),
                        text(body)
                            .font(iced::Font::MONOSPACE)
                            .size(11)
                            .color(c.text),
                    ]
                    .spacing(8),
                )
                .padding(14)
                .width(Length::Fill)
                .style(move |_| panel(c.raised, c.border, 18.0))
                .into(),
            };
            transcript = transcript.push(message);
        }
        let transcript = scrollable(container(transcript).width(Length::Fill).padding([24, 20]))
            .style(design::scroll_style)
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new().width(5).scroller_width(5),
            ))
            .height(Length::Fill)
            .width(Length::Fill);

        let approval: Element<'_, _> = if let Some(request) = &self.approval {
            container(
                column![
                    text("İŞLEM ONAYI").size(13).color(c.accent),
                    text(&request.method).size(12).color(c.muted),
                    text(&request.detail).size(14).color(c.text),
                    row![
                        button("İzin Ver")
                            .on_press(Message::Approve("accept"))
                            .style(move |_, s| button_style(c, true, s)),
                        button("Reddet")
                            .on_press(Message::Approve("decline"))
                            .style(move |_, s| button_style(c, false, s)),
                        button("İptal")
                            .on_press(Message::Approve("cancel"))
                            .style(move |_, s| button_style(c, false, s)),
                    ]
                    .spacing(8),
                ]
                .spacing(8),
            )
            .padding(16)
            .width(Length::Fill)
            .style(move |_| panel(c.raised, c.accent, 10.0))
            .into()
        } else {
            Space::new().height(0).into()
        };

        let editor = text_editor(&self.editor)
            .placeholder("Codex ile çalış")
            .padding([6, 4])
            .style(move |_, _| text_editor::Style {
                background: Background::Color(c.surface),
                border: Border::default(),
                placeholder: c.muted,
                value: c.text,
                selection: c.raised,
            })
            .on_action(Message::Edit)
            .key_binding(|key| {
                if key.key == Key::Named(key::Named::Enter)
                    && !key.modifiers.contains(Modifiers::SHIFT)
                {
                    Some(text_editor::Binding::Custom(Message::Send))
                } else {
                    text_editor::Binding::from_key_press(key)
                }
            })
            .min_height(46)
            .max_height(126);
        let composer = container(
            column![
                editor,
                row![
                    button(icons::icon("plus")).style(move |_, s| design::icon_style(c, s)),
                    row![
                        icons::icon("shield"),
                        text("Tam erişim").size(12).color(c.accent)
                    ]
                    .spacing(4),
                    Space::new().width(Length::Fill),
                    button(
                        text(format!(
                            "{} · {}  ›",
                            self.selected_model.as_deref().unwrap_or(&self.model_label),
                            self.effort.as_deref().map(effort_name).unwrap_or("Düşünme")
                        ))
                        .size(11)
                    )
                    .on_press(Message::ToggleEffort)
                    .style(move |_, s| sidebar_row_style(c, false, s)),
                    button(icons::icon("mic")).style(move |_, s| design::icon_style(c, s)),
                    if self.busy {
                        button(icons::icon("stop"))
                            .on_press(Message::Stop)
                            .style(move |_, s| button_style(c, true, s))
                    } else if self.read_only {
                        button("Devam et")
                            .on_press(Message::ContinueThread)
                            .style(move |_, s| button_style(c, true, s))
                    } else {
                        button(icons::icon("send"))
                            .on_press(Message::Send)
                            .width(32)
                            .height(32)
                            .style(move |_, s| button_style(c, true, s))
                    },
                ]
                .align_y(iced::Alignment::Center),
            ]
            .spacing(8),
        )
        .padding(11)
        .width(Length::Fill)
        .style(move |_| panel(c.surface, Color::from_rgb8(229, 229, 229), 18.0));

        let base = container(
            column![top, transcript, approval, composer]
                .spacing(0)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding([0, 10]),
        )
        .width(Length::Fill)
        .height(Length::Fill);
        let model = self.selected_model.as_deref().unwrap_or(&self.model_label);
        let efforts = self
            .efforts
            .get(model)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let index = self
            .effort
            .as_ref()
            .and_then(|e| efforts.iter().position(|v| v == e))
            .unwrap_or(0);
        let label = efforts
            .get(index)
            .map(|s| effort_name(s))
            .unwrap_or("Düşünme");
        let mut card = column![
            row![
                icons::icon("bolt"),
                Space::new().width(Length::Fill),
                button(icons::icon("refresh"))
                    .on_press(Message::SelectEffort("medium".into()))
                    .style(move |_, s| sidebar_row_style(c, false, s))
            ]
            .width(Length::Fill),
            text(label).size(13).color(c.blue),
            button(text(format!("{model} ›")).size(11))
                .on_press(Message::ToggleModels)
                .style(move |_, s| sidebar_row_style(c, false, s)),
        ]
        .spacing(1)
        .align_x(iced::Alignment::Center);
        if efforts.len() > 1 {
            card = card.push(
                iced::widget::slider(
                    0..=(efforts.len() as u32 - 1),
                    index as u32,
                    Message::SetEffort,
                )
                .step(1u32)
                .width(Length::Fill)
                .style(|_, _| iced::widget::slider::Style {
                    rail: iced::widget::slider::Rail {
                        backgrounds: (
                            Color::from_rgb8(37, 99, 235).into(),
                            Color::from_rgb8(232, 232, 234).into(),
                        ),
                        width: 16.0,
                        border: Border::default().rounded(10.0),
                    },
                    handle: iced::widget::slider::Handle {
                        shape: iced::widget::slider::HandleShape::Circle { radius: 12.0 },
                        background: Color::WHITE.into(),
                        border_width: 1.0,
                        border_color: Color::from_rgb8(220, 220, 220),
                    },
                }),
            );
        }
        if self.model_picker {
            let mut choices = column![].spacing(2);
            for name in &self.models {
                choices = choices.push(
                    button(text(name).size(11))
                        .on_press(Message::SelectModel(name.clone()))
                        .style(move |_, s| sidebar_row_style(c, false, s)),
                );
            }
            card = card.push(scrollable(choices).height(120));
        }
        let popup = container(card)
            .width(245)
            .padding(10)
            .style(move |_| panel(c.surface, c.border, 14.0));
        let center_content: Element<'_, Message> = if self.effort_picker {
            let layer = container(popup)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(iced::Alignment::End)
                .align_y(iced::Alignment::End)
                .padding(iced::Padding {
                    top: 0.0,
                    right: 44.0,
                    bottom: 115.0,
                    left: 0.0,
                });
            iced::widget::stack![base, layer]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else {
            base.into()
        };
        let center = container(center_content)
            .width(if self.files_open {
                Length::FillPortion(4)
            } else {
                Length::Fill
            })
            .height(Length::Fill)
            .style(move |_| container::Style::default().background(c.surface));
        let files_panel: Element<'_, Message> = if self.files_open {
            let mut tabs = row![].spacing(3);
            for &index in self.open_tabs.iter().take(6) {
                if let Some(path) = self.files.get(index) {
                    let name = path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .chars()
                        .take(18)
                        .collect::<String>();
                    let active = self.selected_file == Some(index);
                    tabs = tabs.push(
                        row![
                            button(row![icons::icon("file"), text(name).size(11)].spacing(4))
                                .on_press(Message::SelectFile(index))
                                .style(move |_, s| sidebar_row_style(c, active, s)),
                            button(icons::icon("close"))
                                .on_press(Message::CloseFileTab(index))
                                .style(move |_, s| design::icon_style(c, s)),
                        ]
                        .spacing(1),
                    );
                }
            }
            tabs = tabs.push(
                button(icons::icon("plus"))
                    .on_press(Message::NewFileTab)
                    .style(move |_, s| design::icon_style(c, s)),
            );
            let mut file_list = column![].spacing(1);
            for (index, path) in self.files.iter().enumerate() {
                if path.parent().is_some_and(|parent| {
                    parent != self.cwd
                        && parent
                            .ancestors()
                            .take_while(|a| *a != self.cwd)
                            .any(|a| !self.expanded_folders.contains(a))
                }) {
                    continue;
                }
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                if !self.file_filter.is_empty()
                    && !name
                        .to_lowercase()
                        .contains(&self.file_filter.to_lowercase())
                {
                    continue;
                }
                let depth = path
                    .strip_prefix(&self.cwd)
                    .ok()
                    .map(|p| p.components().count())
                    .unwrap_or(1);
                let icon = if path.is_dir() {
                    "folder"
                } else if path.extension().and_then(|e| e.to_str()) == Some("exe") {
                    "binary"
                } else {
                    "file"
                };
                let guide = format!(
                    "{}{}",
                    "│  ".repeat(depth.saturating_sub(1)),
                    if path.is_dir() {
                        if self.expanded_folders.contains(path) {
                            "⌄"
                        } else {
                            "›"
                        }
                    } else {
                        " "
                    }
                );
                let active = self.selected_file == Some(index);
                file_list = file_list.push(
                    button(
                        row![
                            text(guide).size(12).color(c.muted),
                            icons::icon(icon),
                            text(name).size(12)
                        ]
                        .spacing(4),
                    )
                    .on_press(if path.is_dir() {
                        Message::ToggleFolder(path.clone())
                    } else {
                        Message::SelectFile(index)
                    })
                    .width(Length::Fill)
                    .style(move |_, s| sidebar_row_style(c, active, s)),
                );
            }
            let editor_body: Element<'_, Message> = if self.file_editing {
                if let Some(content) = &self.file_editor {
                    let syntax = self
                        .selected_file
                        .and_then(|i| self.files.get(i))
                        .and_then(|p| p.extension())
                        .and_then(|s| s.to_str())
                        .unwrap_or("txt");
                    text_editor(content)
                        .height(Length::Fill)
                        .font(iced::Font::MONOSPACE)
                        .size(13)
                        .highlight(
                            syntax,
                            if self.appearance == Appearance::Matte {
                                iced::highlighter::Theme::InspiredGitHub
                            } else {
                                iced::highlighter::Theme::Base16Ocean
                            },
                        )
                        .on_action(Message::EditFile)
                        .key_binding(|key| {
                            if key.modifiers.command()
                                && key.key.to_latin(key.physical_key) == Some('s')
                            {
                                Some(text_editor::Binding::Custom(Message::SaveFile))
                            } else {
                                text_editor::Binding::from_key_press(key)
                            }
                        })
                        .into()
                } else {
                    text("Dosya açılmadı").size(13).into()
                }
            } else {
                let mut code_lines = column![].spacing(2);
                for (index, line) in self.file_preview.lines().take(1500).enumerate() {
                    let trimmed = line.trim_start();
                    let line_color = if trimmed.starts_with("//") || trimmed.starts_with('#') {
                        c.muted
                    } else if trimmed.starts_with("use ")
                        || trimmed.starts_with("pub ")
                        || trimmed.starts_with("fn ")
                    {
                        Color::from_rgb8(176, 67, 46)
                    } else {
                        c.text
                    };
                    code_lines = code_lines.push(
                        row![
                            container(text((index + 1).to_string()).size(11).color(c.muted))
                                .width(32)
                                .align_x(iced::Alignment::End),
                            rich_text(code_spans(line, line_color, c))
                                .size(12)
                                .font(iced::Font::MONOSPACE)
                                .width(Length::Fill),
                        ]
                        .spacing(14),
                    );
                }
                if self.file_preview == "Bu dosya metin olarak önizlenemiyor."
                    || self.file_preview == "Önizleme için dosya çok büyük veya okunamıyor."
                {
                    Element::from(
                        container(
                            column![
                                icons::icon("binary"),
                                text("İkili dosya önizlemeleri henüz desteklenmiyor")
                                    .size(15)
                                    .color(c.text),
                                text("Görüntülemek için bu dosyayı başka bir uygulamada aç")
                                    .size(12)
                                    .color(c.muted)
                            ]
                            .spacing(8)
                            .align_x(iced::Alignment::Center),
                        )
                        .center_x(Length::Fill)
                        .center_y(Length::Fill)
                        .width(Length::Fill)
                        .height(Length::Fill),
                    )
                } else {
                    scrollable(container(code_lines).padding([8, 12]))
                        .height(Length::Fill)
                        .style(design::scroll_style)
                        .direction(scrollable::Direction::Vertical(
                            scrollable::Scrollbar::new().width(5).scroller_width(5),
                        ))
                        .into()
                }
            };
            let file_actions: Element<'_, Message> = if self.file_editing {
                row![
                    button(if self.file_dirty {
                        "Kaydet *"
                    } else {
                        "Kaydet"
                    })
                    .on_press(Message::SaveFile)
                    .style(move |_, s| button_style(c, true, s)),
                    button("Kapat")
                        .on_press(Message::CloseEditor)
                        .style(move |_, s| sidebar_row_style(c, false, s)),
                ]
                .spacing(6)
                .into()
            } else {
                button("Düzenle")
                    .on_press(Message::EditSelectedFile)
                    .style(move |_, s| sidebar_row_style(c, false, s))
                    .into()
            };
            let code = column![
                container(row![
                    tabs,
                    Space::new().width(Length::Fill),
                    button(icons::icon("sidebar"))
                        .on_press(Message::ToggleTree)
                        .style(move |_, s| design::icon_style(c, s))
                ])
                .height(36)
                .padding([3, 10])
                .width(Length::Fill)
                .style(move |_| container::Style::default().background(c.background)),
                container(row![
                    text(
                        self.selected_file
                            .and_then(|i| self.files.get(i))
                            .map(|p| p.strip_prefix(&self.cwd).unwrap_or(p).display().to_string())
                            .unwrap_or_default()
                    )
                    .size(11)
                    .color(c.muted),
                    Space::new().width(Length::Fill),
                    file_actions,
                    button(icons::icon("refresh"))
                        .on_press(Message::SelectFile(self.selected_file.unwrap_or(0)))
                        .style(move |_, s| design::icon_style(c, s))
                ])
                .height(36)
                .padding([6, 12]),
                editor_body,
                if let Some(error) = &self.file_error {
                    text(error).size(12).color(Color::from_rgb8(172, 54, 48))
                } else {
                    text("").size(1)
                },
            ]
            .width(Length::Fill)
            .height(Length::Fill);
            let tree = column![
                container(
                    row![
                        icons::icon("folder"),
                        text(
                            self.cwd
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string()
                        )
                        .size(12)
                        .color(c.text),
                        Space::new().width(Length::Fill),
                        icons::icon("chevron")
                    ]
                    .spacing(6)
                )
                .padding(8)
                .width(Length::Fill)
                .style(move |_| panel(c.surface, c.border, 8.0)),
                text_input("Dosyaları filtrele...", &self.file_filter)
                    .on_input(Message::FileFilterChanged)
                    .padding(7),
                scrollable(file_list)
                    .height(Length::Fill)
                    .style(design::scroll_style)
                    .direction(scrollable::Direction::Vertical(
                        scrollable::Scrollbar::new().width(5).scroller_width(5)
                    )),
            ]
            .spacing(10)
            .padding(8)
            .width(if self.window_width >= 1800.0 {
                230
            } else {
                185
            });
            let mut panes = row![container(code).width(Length::Fill).height(Length::Fill)];
            if self.tree_open && self.window_width >= 1100.0 {
                panes = panes.push(
                    container(tree)
                        .height(Length::Fill)
                        .style(move |_| panel(c.surface, c.border, 0.0)),
                );
            }
            container(panes.height(Length::Fill))
                .width(Length::FillPortion(5))
                .height(Length::Fill)
                .style(move |_| panel(c.surface, c.border, 0.0))
                .into()
        } else {
            Space::new().width(0).into()
        };
        let mut menu_bar = row![].spacing(8);
        for name in ["Dosya", "Düzenle", "Görünüm", "Yardım"] {
            let active = self.open_menu == Some(name);
            menu_bar = menu_bar.push(
                button(text(name).size(12))
                    .on_press(Message::Menu(name))
                    .style(move |_, s| sidebar_row_style(c, active, s)),
            );
        }
        let menu = container(
            row![
                button(icons::icon("sidebar"))
                    .on_press(Message::ToggleSidebar)
                    .style(move |_, s| design::icon_style(c, s)),
                button(icons::icon("back")).style(move |_, s| design::icon_style(c, s)),
                button(icons::icon("forward")).style(move |_, s| design::icon_style(c, s)),
                menu_bar,
                button(" ")
                    .on_press(Message::DragWindow)
                    .width(Length::Fill)
                    .height(28)
                    .style(move |_, _| button::Style::default()),
                button(icons::icon("minus"))
                    .on_press(Message::MinimizeWindow)
                    .style(move |_, s| design::icon_style(c, s)),
                button(icons::icon("maximize"))
                    .on_press(Message::MaximizeWindow)
                    .style(move |_, s| design::icon_style(c, s)),
                button(icons::icon("close"))
                    .on_press(Message::CloseWindow)
                    .style(move |_, s| design::icon_style(c, s)),
            ]
            .align_y(iced::Alignment::Center)
            .spacing(4),
        )
        .width(Length::Fill)
        .height(36)
        .padding([2, 8]);
        let actions: Vec<(&str, Message)> = match self.open_menu {
            Some("Dosya") => vec![
                ("Yeni sohbet", Message::NewThread),
                ("Kaydet", Message::SaveFile),
            ],
            Some("Düzenle") => vec![
                ("Dosyayı düzenle", Message::EditSelectedFile),
                ("Kaydet", Message::SaveFile),
            ],
            Some("Görünüm") => vec![
                ("Dosya paneli", Message::ToggleFiles),
                ("Yan panel", Message::ToggleSidebar),
                ("Temayı değiştir", Message::ToggleAppearance),
            ],
            Some("Yardım") => vec![("Tanılama", Message::ToggleDiagnostics)],
            _ => vec![],
        };
        let mut menu_items = row![].spacing(6);
        for (label, action) in actions {
            menu_items = menu_items.push(
                button(text(label).size(12))
                    .on_press(action)
                    .style(move |_, s| sidebar_row_style(c, false, s)),
            );
        }
        let mut layout = column![menu];
        if self.open_menu.is_some() {
            layout = layout.push(container(menu_items).padding([4, 16]));
        }
        container(layout.push(row![sidebar, center, files_panel].height(Length::Fill)))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_| container::Style::default().background(c.background))
            .into()
    }
}

fn list_files(cwd: &PathBuf) -> Vec<PathBuf> {
    fn walk(dir: &PathBuf, depth: usize, files: &mut Vec<PathBuf>) {
        if depth > 3 || files.len() >= 100 {
            return;
        }
        let mut entries = std::fs::read_dir(dir)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|item| item.path())
            .collect::<Vec<_>>();
        entries.sort_by(|a, b| {
            b.is_dir()
                .cmp(&a.is_dir())
                .then_with(|| a.file_name().cmp(&b.file_name()))
        });
        for path in entries {
            if files.len() >= 100 {
                break;
            }
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if matches!(name.as_ref(), ".git" | "target" | "node_modules" | ".venv") {
                continue;
            }
            files.push(path.clone());
            if path.is_dir() {
                walk(&path, depth + 1, files);
            }
        }
    }
    let mut files = Vec::new();
    walk(cwd, 0, &mut files);
    files
}

fn find_default_file(files: &[PathBuf]) -> Option<usize> {
    files
        .iter()
        .position(|p| p.file_name().is_some_and(|n| n == "main.rs"))
        .or_else(|| {
            files
                .iter()
                .position(|p| p.file_name().is_some_and(|n| n == "README.md"))
        })
}

fn quota_card(limits: &Value, c: Colors) -> Element<'static, Message> {
    let plan = limits
        .get("planType")
        .and_then(Value::as_str)
        .unwrap_or("Hesap");
    let mut rows = column![text(format!("Kullanım kaynağı: {plan} planı"))
        .size(11)
        .color(c.muted)]
    .spacing(9);
    for (key, fallback) in [
        ("primary", "5 saatlik sınır"),
        ("secondary", "Haftalık limit"),
    ] {
        let window = &limits[key];
        if let Some(used) = window.get("usedPercent").and_then(Value::as_f64) {
            let minutes = window
                .get("windowDurationMins")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let label = match minutes {
                300 => "5 saatlik sınır".to_string(),
                10080 => "Haftalık limit".to_string(),
                0 => fallback.into(),
                _ => format!("{minutes} dakikalık sınır"),
            };
            rows = rows.push(row![
                text(label).size(12).color(c.text),
                Space::new().width(Length::Fill),
                text(format!("%{:.0} kaldı", (100.0 - used).clamp(0.0, 100.0)))
                    .size(12)
                    .color(c.text)
            ]);
        }
    }
    let credit = limits
        .pointer("/credits/balance")
        .and_then(Value::as_str)
        .unwrap_or("Bilinmiyor");
    rows = rows.push(row![
        text("Krediler").size(12).color(c.text),
        Space::new().width(Length::Fill),
        text(if credit == "Bilinmiyor" {
            credit.to_string()
        } else {
            format!("{credit} kredi")
        })
        .size(12)
        .color(c.text)
    ]);
    rows = rows.push(
        button("Yenile")
            .on_press(Message::RefreshLimits)
            .style(move |_, s| sidebar_row_style(c, false, s)),
    );
    container(rows)
        .width(260)
        .padding(12)
        .style(move |_| panel(c.surface, c.border, 15.0))
        .into()
}

fn effort_name(value: &str) -> &str {
    match value {
        "minimal" | "low" => "Kısa",
        "medium" => "Orta",
        "high" => "Ayrıntılı",
        "xhigh" => "Çok ayrıntılı",
        _ => value,
    }
}

fn quota_details(limits: &Value) -> String {
    let mut lines = Vec::new();
    if let Some(plan) = limits.get("planType").and_then(Value::as_str) {
        lines.push(format!("Plan · {plan}"));
    }
    for key in ["primary", "secondary"] {
        let window = &limits[key];
        if let Some(used) = window.get("usedPercent").and_then(Value::as_f64) {
            let duration = window
                .get("windowDurationMins")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let reset = window
                .get("resetsAt")
                .and_then(Value::as_u64)
                .map(|ts| {
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs();
                    format!(
                        " · Sıfırlanma {} dk sonra",
                        ts.saturating_sub(now).div_ceil(60)
                    )
                })
                .unwrap_or_default();
            let label = match duration {
                300 => "5 saatlik sınır".to_string(),
                10080 => "Haftalık limit".to_string(),
                _ => format!("{duration} dk aralığı"),
            };
            lines.push(format!(
                "{label} · %{:.0} kaldı{reset}",
                (100.0 - used).clamp(0.0, 100.0)
            ));
        }
    }
    if let Some(balance) = limits.pointer("/credits/balance").and_then(Value::as_str) {
        lines.push(format!("Krediler · {balance} kredi"));
    }
    if lines.is_empty() {
        "Kota ayrıntıları bilinmiyor.".into()
    } else {
        lines.join("\n")
    }
}

fn quota_label(limits: &Value) -> String {
    let mut parts = Vec::new();
    for key in ["primary", "secondary"] {
        if let Some(used) = limits[key].get("usedPercent").and_then(Value::as_f64) {
            let duration = limits[key]
                .get("windowDurationMins")
                .and_then(Value::as_u64)
                .map(|m| {
                    if m == 10080 {
                        "Haftalık".to_string()
                    } else {
                        format!("{} dk", m)
                    }
                })
                .unwrap_or_else(|| "Kota".into());
            parts.push(format!(
                "{duration} %{:.0} kaldı",
                (100.0 - used).clamp(0.0, 100.0)
            ));
        }
    }
    if parts.is_empty() {
        "Kota bilinmiyor".into()
    } else {
        parts.join(" · ")
    }
}

fn read_preview(path: &PathBuf) -> String {
    if path.is_dir() {
        return "Klasör".into();
    }
    match std::fs::metadata(path) {
        Ok(meta) if meta.len() <= 128 * 1024 => std::fs::read_to_string(path)
            .unwrap_or_else(|_| "Bu dosya metin olarak önizlenemiyor.".into()),
        _ => "Önizleme için dosya çok büyük veya okunamıyor.".into(),
    }
}

fn code_spans(
    line: &str,
    base: Color,
    c: Colors,
) -> Vec<iced::widget::text::Span<'static, (), iced::Font>> {
    let mut result = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.peek().copied() {
        if ch == '/' && chars.clone().nth(1) == Some('/') {
            let rest: String = chars.by_ref().collect();
            result.push(span(rest).color(c.muted));
            break;
        }
        if ch == '"' {
            let mut token = String::new();
            token.push(chars.next().unwrap());
            let mut escaped = false;
            for next in chars.by_ref() {
                token.push(next);
                if next == '"' && !escaped {
                    break;
                }
                escaped = next == '\\' && !escaped;
            }
            result.push(span(token).color(Color::from_rgb8(152, 78, 40)));
        } else if ch.is_alphabetic() || ch == '_' {
            let mut token = String::new();
            while let Some(next) = chars.peek().copied() {
                if next.is_alphanumeric() || next == '_' {
                    token.push(chars.next().unwrap());
                } else {
                    break;
                }
            }
            let color = if matches!(
                token.as_str(),
                "fn" | "let"
                    | "pub"
                    | "use"
                    | "mod"
                    | "struct"
                    | "enum"
                    | "impl"
                    | "match"
                    | "if"
                    | "else"
                    | "for"
                    | "while"
                    | "return"
                    | "mut"
            ) {
                Color::from_rgb8(167, 55, 90)
            } else if token.chars().next().is_some_and(char::is_uppercase) {
                Color::from_rgb8(46, 86, 165)
            } else {
                base
            };
            result.push(span(token).color(color));
        } else if ch.is_ascii_digit() {
            let mut token = String::new();
            while let Some(next) = chars.peek().copied() {
                if next.is_ascii_digit() {
                    token.push(chars.next().unwrap());
                } else {
                    break;
                }
            }
            result.push(span(token).color(Color::from_rgb8(39, 104, 154)));
        } else {
            result.push(span(chars.next().unwrap().to_string()).color(base));
        }
    }
    if result.is_empty() {
        result.push(span(" ".to_string()).color(base));
    }
    result
}

fn thread_entry(value: &Value) -> Option<ThreadEntry> {
    let id = value.get("id")?.as_str()?.to_string();
    let title = value
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .or_else(|| value.get("preview").and_then(Value::as_str))
        .unwrap_or("Yeni sohbet")
        .lines()
        .next()
        .unwrap_or("Yeni sohbet")
        .chars()
        .take(56)
        .collect::<String>();
    let cwd = value
        .get("cwd")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    Some(ThreadEntry { id, title, cwd })
}

fn messages_from_thread(value: &Value) -> Vec<ChatMessage> {
    let mut messages = Vec::new();
    if let Some(turns) = value.get("turns").and_then(Value::as_array) {
        for turn in turns.iter().rev().take(80).rev() {
            if let Some(items) = turn.get("items").and_then(Value::as_array) {
                for item in items {
                    let role = match item.get("type").and_then(Value::as_str) {
                        Some("userMessage") => Role::User,
                        Some("agentMessage") => Role::Assistant,
                        Some("commandExecution" | "fileChange") => Role::Tool,
                        _ => continue,
                    };
                    let body = match role {
                        Role::User => item
                            .get("content")
                            .and_then(Value::as_array)
                            .map(|content| {
                                content
                                    .iter()
                                    .filter_map(|part| part.get("text").and_then(Value::as_str))
                                    .collect::<Vec<_>>()
                                    .join("\n")
                            })
                            .unwrap_or_default(),
                        Role::Assistant => item
                            .get("text")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                        Role::Tool => item
                            .get("command")
                            .and_then(Value::as_str)
                            .unwrap_or("Dosya değişikliği")
                            .chars()
                            .take(180)
                            .collect(),
                    };
                    if !body.is_empty() {
                        messages.push(ChatMessage { role, body });
                    }
                }
            }
        }
    }
    messages
}

impl Drop for State {
    fn drop(&mut self) {
        self.bridge.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_messages_in_turn_order() {
        let thread = json!({"turns":[
            {"items":[{"type":"userMessage","content":[{"type":"text","text":"Merhaba"}]},
                       {"type":"agentMessage","text":"Selam"}]},
            {"items":[{"type":"commandExecution","command":"cargo check"},
                       {"type":"agentMessage","text":"Derleme geçti"}]}
        ]});
        let messages = messages_from_thread(&thread);
        assert_eq!(messages.len(), 4);
        assert_eq!(messages[0].body, "Merhaba");
        assert_eq!(messages[2].role, Role::Tool);
        assert_eq!(messages[3].body, "Derleme geçti");
    }

    #[test]
    fn file_tree_scan_benchmark() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let start = std::time::Instant::now();
        let mut count = 0;
        for _ in 0..100 {
            count = list_files(&root).len();
        }
        assert!(count <= 100);
        eprintln!(
            "100 bounded file-tree scans ({count} entries): {:?}",
            start.elapsed()
        );
    }
}
