use gpui::{
    div, App, Context, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, Render, Styled, Window,
};

pub struct TextInput {
    focus_handle: FocusHandle,
    content: String,
    cursor: usize,
    placeholder: String,
    flat: bool,
}

impl TextInput {
    pub fn new(cx: &mut Context<Self>, placeholder: &str) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            content: String::new(),
            cursor: 0,
            placeholder: placeholder.to_string(),
            flat: false,
        }
    }

    /// Borderless transparent variant for embedding inside a composer pill.
    pub fn new_flat(cx: &mut Context<Self>, placeholder: &str) -> Self {
        let mut input = Self::new(cx, placeholder);
        input.flat = true;
        input
    }

    pub fn content(&self) -> &str {
        &self.content
    }

    pub fn clear(&mut self) {
        self.content.clear();
        self.cursor = 0;
    }

    pub fn set_content(&mut self, content: &str) {
        self.content = content.to_string();
        self.cursor = self.content.len();
    }

    pub fn placeholder(&self) -> &str {
        &self.placeholder
    }

    pub fn set_placeholder(&mut self, placeholder: &str) {
        self.placeholder = placeholder.to_string();
    }

    fn handle_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        match keystroke.key.as_str() {
            "backspace" => {
                let (content, cursor) = delete_before_cursor(&self.content, self.cursor);
                self.content = content;
                self.cursor = cursor;
            }
            "delete" => {
                let (content, cursor) = delete_after_cursor(&self.content, self.cursor);
                self.content = content;
                self.cursor = cursor;
            }
            "left" => {
                self.cursor = prev_boundary(&self.content, self.cursor);
            }
            "right" => {
                self.cursor = next_boundary(&self.content, self.cursor);
            }
            "enter" if keystroke.modifiers.shift => {
                let (content, cursor) = insert_at(&self.content, self.cursor, "\n");
                self.content = content;
                self.cursor = cursor;
            }
            "home" => self.cursor = 0,
            "end" => self.cursor = self.content.len(),
            _ => {
                if keystroke.modifiers.control
                    || keystroke.modifiers.alt
                    || keystroke.modifiers.platform
                {
                    return;
                }
                if let Some(chars) = &keystroke.key_char {
                    let text: String = chars.chars().filter(|ch| !ch.is_control()).collect();
                    if !text.is_empty() {
                        let (content, cursor) = insert_at(&self.content, self.cursor, &text);
                        self.content = content;
                        self.cursor = cursor;
                    }
                }
            }
        }
        cx.notify();
    }

    fn display_text(&self) -> String {
        if self.content.is_empty() {
            self.placeholder.clone()
        } else {
            let mut display = self.content.clone();
            display.insert(self.cursor, '|');
            display
        }
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TextInput {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_empty = self.content.is_empty();
        let mut element = div()
            .id(("text-input", cx.entity_id()))
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|input, _event, window, cx| {
                    window.focus(&input.focus_handle, cx);
                }),
            )
            .w_full()
            .text_base()
            .text_color(if is_empty {
                gpui::rgba(crate::theme::TEXT_MUTED)
            } else {
                gpui::rgba(crate::theme::TEXT)
            });
        element = if self.flat {
            element.px_1().py_1()
        } else {
            element
                .px_3()
                .py_2()
                .rounded_md()
                .bg(gpui::rgba(crate::theme::BG_INPUT))
                .border_1()
                .border_color(gpui::rgba(crate::theme::BORDER_STRONG))
        };
        element.child(self.display_text())
    }
}

fn prev_boundary(content: &str, cursor: usize) -> usize {
    content[..cursor]
        .char_indices()
        .last()
        .map(|(index, _)| index)
        .unwrap_or(0)
}

fn next_boundary(content: &str, cursor: usize) -> usize {
    content[cursor..]
        .char_indices()
        .nth(1)
        .map(|(offset, _)| cursor + offset)
        .unwrap_or(content.len())
}

fn insert_at(content: &str, cursor: usize, text: &str) -> (String, usize) {
    let mut next = String::with_capacity(content.len() + text.len());
    next.push_str(&content[..cursor]);
    next.push_str(text);
    next.push_str(&content[cursor..]);
    (next, cursor + text.len())
}

fn delete_before_cursor(content: &str, cursor: usize) -> (String, usize) {
    if cursor == 0 {
        return (content.to_string(), 0);
    }
    let start = prev_boundary(content, cursor);
    let mut next = String::with_capacity(content.len());
    next.push_str(&content[..start]);
    next.push_str(&content[cursor..]);
    (next, start)
}

fn delete_after_cursor(content: &str, cursor: usize) -> (String, usize) {
    if cursor >= content.len() {
        return (content.to_string(), cursor);
    }
    let end = next_boundary(content, cursor);
    let mut next = String::with_capacity(content.len());
    next.push_str(&content[..cursor]);
    next.push_str(&content[end..]);
    (next, cursor)
}

#[cfg(test)]
mod tests {
    use super::{
        delete_after_cursor, delete_before_cursor, insert_at, next_boundary, prev_boundary,
    };

    #[test]
    fn insert_at_cursor_extends_content() {
        assert_eq!(insert_at("ac", 1, "b"), ("abc".to_string(), 2));
    }

    #[test]
    fn delete_before_cursor_removes_previous_character() {
        assert_eq!(delete_before_cursor("abc", 2), ("ac".to_string(), 1));
    }

    #[test]
    fn delete_after_cursor_removes_next_character() {
        assert_eq!(delete_after_cursor("abc", 1), ("ac".to_string(), 1));
    }

    #[test]
    fn boundaries_move_by_character() {
        assert_eq!(prev_boundary("abc", 2), 1);
        assert_eq!(next_boundary("abc", 1), 2);
    }
}
