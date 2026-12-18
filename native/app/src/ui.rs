use std::path::PathBuf;
use std::time::Duration;

use dxa_core::config::AppConfig;
use dxa_core::dates::StudyWindow;
use dxa_core::orthanc::{self, OrthancClient, Study};
use gpui::{
    div, prelude::*, px, rgb, uniform_list, ClickEvent, Context, Entity, IntoElement,
    ListSizingBehavior, ParentElement, PathPromptOptions, Render, SharedString, Window,
};

use crate::text_input::TextInput;

pub struct Workspace {
    config_path: SharedString,
    timeout_secs: u64,
    client: OrthancClient,
    base_url: Entity<TextInput>,
    find_path: Entity<TextInput>,
    create_path: Entity<TextInput>,
    find_user: Entity<TextInput>,
    find_pass: Entity<TextInput>,
    create_user: Entity<TextInput>,
    create_pass: Entity<TextInput>,
    filter: Entity<TextInput>,
    jpg_path: Entity<TextInput>,
    study_window: StudyWindow,
    studies: Vec<Study>,
    visible: Vec<usize>,
    selected_id: Option<String>,
    busy: bool,
    status: SharedString,
    status_error: bool,
}

impl Workspace {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let (config, path, load_error) = AppConfig::load();
        let client = OrthancClient::new(Duration::from_secs(config.timeout_secs))
            .or_else(|_| OrthancClient::new(Duration::from_secs(120)))
            .expect("HTTP client");
        let status = load_error
            .map(|err| format!("Config was reset to defaults: {err}"))
            .unwrap_or_else(|| "Set the Orthanc URL, then load studies.".into());
        let status_error = status.starts_with("Config was reset");
        let base_url = field(cx, "http://127.0.0.1:8042", &config.base_url, false);
        let find_path = field(cx, "/tools/find", &config.find_path, false);
        let create_path = field(
            cx,
            "/orthanc/tools/create-dicom",
            &config.create_path,
            false,
        );
        let find_user = field(cx, "find user", &config.find_username, false);
        let find_pass = field(cx, "find password", &config.find_password, true);
        let create_user = field(cx, "create user", &config.create_username, false);
        let create_pass = field(cx, "create password", &config.create_password, true);
        let filter = field(cx, "Accession, patient id, or name", "", false);
        let jpg_path = field(cx, "Path to VFA JPEG", "", false);
        Self {
            config_path: path.display().to_string().into(),
            timeout_secs: config.timeout_secs,
            client,
            base_url,
            find_path,
            create_path,
            find_user,
            find_pass,
            create_user,
            create_pass,
            filter,
            jpg_path,
            study_window: StudyWindow::Today,
            studies: Vec::new(),
            visible: Vec::new(),
            selected_id: None,
            busy: false,
            status: status.into(),
            status_error,
        }
    }

    fn read_config(&self, cx: &gpui::App) -> AppConfig {
        AppConfig {
            base_url: value(&self.base_url, cx),
            find_path: value(&self.find_path, cx),
            create_path: value(&self.create_path, cx),
            find_username: value(&self.find_user, cx),
            find_password: value(&self.find_pass, cx),
            create_username: value(&self.create_user, cx),
            create_password: value(&self.create_pass, cx),
            timeout_secs: self.timeout_secs,
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let config = self.read_config(cx);
        match config.save() {
            Ok(path) => {
                self.config_path = path.display().to_string().into();
                self.status = format!("Saved {}", path.display()).into();
                self.status_error = false;
            }
            Err(err) => {
                self.status = err.to_string().into();
                self.status_error = true;
            }
        }
        cx.notify();
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let config = self.read_config(cx);
        let window = self.study_window;
        let client = self.client.clone();
        self.busy = true;
        self.status = "Loading studies…".into();
        self.status_error = false;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let started = std::time::Instant::now();
            let result = cx
                .background_spawn(async move { orthanc::find_studies(&client, &config, window) })
                .await;
            let elapsed = started.elapsed();
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(studies) => {
                        let count = studies.len();
                        this.studies = studies;
                        this.selected_id = None;
                        this.status =
                            format!("Loaded {count} studies in {} ms", elapsed.as_millis()).into();
                        this.status_error = false;
                    }
                    Err(err) => {
                        this.status = err.to_string().into();
                        this.status_error = true;
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn browse(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select VFA JPG".into()),
        });
        cx.spawn(async move |this, cx| {
            let path = match receiver.await {
                Ok(Ok(Some(mut paths))) => paths.pop(),
                _ => None,
            };
            let Some(path) = path else {
                return;
            };
            let text = path.display().to_string();
            this.update(cx, |this, cx| {
                this.jpg_path
                    .update(cx, |input, cx| input.set_text(text, cx));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn attach(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(study_id) = self.selected_id.clone() else {
            self.fail("Select a study first");
            cx.notify();
            return;
        };
        let path = PathBuf::from(self.jpg_path.read(cx).content().trim());
        if path.as_os_str().is_empty() {
            self.fail("Choose a JPEG");
            cx.notify();
            return;
        }
        let config = self.read_config(cx);
        let client = self.client.clone();
        self.busy = true;
        self.status = "Reading JPEG and attaching…".into();
        self.status_error = false;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    orthanc::attach_jpeg(&client, &config, &study_id, &path)
                })
                .await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(timing) => {
                        let id_suffix = if timing.orthanc_id.is_empty() {
                            String::new()
                        } else {
                            format!(" id {}", timing.orthanc_id)
                        };
                        this.status = format!(
                            "Attached in {} ms (encode {:.1} ms, upload {} ms){id_suffix}",
                            (timing.encode + timing.upload).as_millis(),
                            timing.encode.as_secs_f64() * 1000.0,
                            timing.upload.as_millis(),
                        )
                        .into();
                        this.status_error = false;
                    }
                    Err(err) => {
                        this.status = err.to_string().into();
                        this.status_error = true;
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn fail(&mut self, message: &str) {
        self.status = message.to_string().into();
        self.status_error = true;
    }

    fn recompute_visible(&mut self, cx: &gpui::App) {
        let query = self.filter.read(cx).content().trim().to_lowercase();
        self.visible = self
            .studies
            .iter()
            .enumerate()
            .filter_map(|(index, study)| {
                if query.is_empty() || study.label_lower.contains(&query) {
                    Some(index)
                } else {
                    None
                }
            })
            .collect();
    }

    fn choice(
        &self,
        id: &'static str,
        window: StudyWindow,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.study_window == window;
        div()
            .id(id)
            .h(px(CONTROL_H))
            .px_3()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .rounded_md()
            .cursor_pointer()
            .bg(if active { rgb(0x2563eb) } else { rgb(0x27272a) })
            .text_color(rgb(0xf4f4f5))
            .child(window.label())
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.study_window = window;
                this.refresh(cx);
            }))
    }
}

impl Render for Workspace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.recompute_visible(cx);
        let count = self.visible.len();
        let selected = self
            .selected_id
            .as_ref()
            .and_then(|id| self.studies.iter().find(|study| &study.id == id))
            .map(|study| study.label.clone())
            .unwrap_or_else(|| "No study selected".into());
        let status_color = if self.status_error {
            rgb(0xfca5a5)
        } else {
            rgb(0xbbf7d0)
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x111113))
            .text_color(rgb(0xf4f4f5))
            .text_sm()
            .p(px(16.))
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().text_xl().child("DXA VFA Attach"))
                    .child(
                        div()
                            .w_full()
                            .text_xs()
                            .text_color(rgb(0xa1a1aa))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(format!("Config {}", self.config_path)),
                    ),
            )
            .child(labeled("Base URL", self.base_url.clone()))
            .child(
                div()
                    .flex()
                    .w_full()
                    .gap(px(12.))
                    .items_end()
                    .child(column(labeled("Find path", self.find_path.clone())))
                    .child(column(labeled(
                        "Create DICOM path",
                        self.create_path.clone(),
                    ))),
            )
            .child(
                div()
                    .flex()
                    .w_full()
                    .gap(px(12.))
                    .items_end()
                    .child(column(labeled("Find user", self.find_user.clone())))
                    .child(column(labeled("Find password", self.find_pass.clone())))
                    .child(column(labeled("Create user", self.create_user.clone())))
                    .child(column(labeled("Create password", self.create_pass.clone()))),
            )
            .child(
                div()
                    .flex()
                    .w_full()
                    .gap(px(8.))
                    .items_center()
                    .child(self.choice("range-today", StudyWindow::Today, cx))
                    .child(self.choice("range-7", StudyWindow::LastDays(7), cx))
                    .child(self.choice("range-14", StudyWindow::LastDays(14), cx))
                    .child(self.choice("range-60", StudyWindow::LastDays(60), cx))
                    .child(self.choice("range-all", StudyWindow::All, cx))
                    .child(div().flex_1())
                    .child(button("load", "Load studies", cx, |this, cx| {
                        this.refresh(cx)
                    }))
                    .child(button("save", "Save connection", cx, |this, cx| {
                        this.save(cx)
                    })),
            )
            .child(labeled("Filter", self.filter.clone()))
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .min_h(px(160.))
                    .border_1()
                    .border_color(rgb(0x3f3f46))
                    .rounded_md()
                    .bg(rgb(0x18181b))
                    .child(
                        uniform_list(
                            "studies",
                            count,
                            cx.processor(
                                |this: &mut Workspace,
                                 range: std::ops::Range<usize>,
                                 _window: &mut Window,
                                 cx: &mut Context<Workspace>| {
                                    let mut rows = Vec::new();
                                    for index in range {
                                        let Some(&study_index) = this.visible.get(index) else {
                                            continue;
                                        };
                                        let id = this.studies[study_index].id.clone();
                                        let label = this.studies[study_index].label.clone();
                                        let selected =
                                            this.selected_id.as_deref() == Some(id.as_str());
                                        let clicked = id.clone();
                                        rows.push(
                                            div()
                                                .id(SharedString::from(id))
                                                .h(px(CONTROL_H))
                                                .w_full()
                                                .px(px(8.))
                                                .flex()
                                                .items_center()
                                                .cursor_pointer()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .bg(if selected {
                                                    rgb(0x1d4ed8)
                                                } else {
                                                    rgb(0x18181b)
                                                })
                                                .when(!selected, |row| {
                                                    row.hover(|style| style.bg(rgb(0x27272a)))
                                                })
                                                .on_click(cx.listener(
                                                    move |this, _: &ClickEvent, _, cx| {
                                                        this.selected_id = Some(clicked.clone());
                                                        cx.notify();
                                                    },
                                                ))
                                                .child(label),
                                        );
                                    }
                                    rows
                                },
                            ),
                        )
                        .with_sizing_behavior(ListSizingBehavior::Infer)
                        .size_full(),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(0xa1a1aa))
                    .child(format!("{count} shown · {selected}")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap(px(4.))
                    .child(field_label("VFA JPEG"))
                    .child(
                        div()
                            .flex()
                            .w_full()
                            .gap(px(8.))
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .overflow_hidden()
                                    .child(self.jpg_path.clone()),
                            )
                            .child(button("browse", "Browse", cx, |this, cx| this.browse(cx)))
                            .child(button("attach", "Attach JPEG", cx, |this, cx| {
                                this.attach(cx)
                            })),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(status_color)
                    .child(self.status.clone()),
            )
    }
}

fn field(
    cx: &mut Context<Workspace>,
    placeholder: &str,
    value: &str,
    obscure: bool,
) -> Entity<TextInput> {
    let placeholder = placeholder.to_string();
    let value = value.to_string();
    cx.new(move |cx| TextInput::with_text(placeholder, value, obscure, cx))
}

fn value(input: &Entity<TextInput>, cx: &gpui::App) -> String {
    input.read(cx).content().trim().to_string()
}

const CONTROL_H: f32 = 32.;

fn field_label(title: &'static str) -> impl IntoElement {
    div()
        .h(px(16.))
        .text_xs()
        .text_color(rgb(0xa1a1aa))
        .whitespace_nowrap()
        .overflow_hidden()
        .text_ellipsis()
        .child(title)
}

fn column(child: impl IntoElement) -> impl IntoElement {
    div().flex_1().min_w(px(0.)).overflow_hidden().child(child)
}

fn labeled(title: &'static str, field: Entity<TextInput>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(4.))
        .child(field_label(title))
        .child(field)
}

fn button(
    id: &'static str,
    label: &'static str,
    cx: &mut Context<Workspace>,
    on_click: impl Fn(&mut Workspace, &mut Context<Workspace>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(CONTROL_H))
        .px_3()
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .rounded_md()
        .cursor_pointer()
        .bg(rgb(0x2563eb))
        .text_color(rgb(0xf8fafc))
        .child(label)
        .hover(|style| style.bg(rgb(0x1d4ed8)))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| on_click(this, cx)))
}
