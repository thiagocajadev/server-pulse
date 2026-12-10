//! The color theme: the four choices and, in the browser, where the choice is kept.

#[cfg(feature = "hydrate")]
use leptos::prelude::{document, window};
#[cfg(feature = "hydrate")]
use leptos::wasm_bindgen::JsCast;
#[cfg(feature = "hydrate")]
use leptos::web_sys::{Element, HtmlElement};

/// Runs in <head> before the first paint, so a saved theme never flashes the wrong colors.
/// The keys must match Theme::key; a test checks it.
pub const EARLY_SCRIPT: &str = "try{var t=localStorage.getItem('theme');if(t==='light'||t==='dark'||t==='contrast')document.documentElement.dataset.theme=t}catch(e){}";

/// The four color themes the panel can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    /// Sistema — follow the operating system preference
    #[default]
    Auto,
    /// Claro — light theme
    Light,
    /// Escuro — dark theme
    Dark,
    /// Alto contraste — high contrast theme
    Contrast,
}

impl Theme {
    /// All themes in the order they appear in the menu.
    pub const ALL: [Theme; 4] = [Theme::Auto, Theme::Light, Theme::Dark, Theme::Contrast];

    /// The key stored in localStorage and used on data-theme.
    pub fn key(self) -> &'static str {
        match self {
            Theme::Auto => "auto",
            Theme::Light => "light",
            Theme::Dark => "dark",
            Theme::Contrast => "contrast",
        }
    }

    /// Human-readable label for the menu.
    pub fn label(self) -> &'static str {
        match self {
            Theme::Auto => "Sistema",
            Theme::Light => "Claro",
            Theme::Dark => "Escuro",
            Theme::Contrast => "Alto contraste",
        }
    }

    /// Icon name from the sprite.
    pub fn icon(self) -> &'static str {
        match self {
            Theme::Auto => "monitor",
            Theme::Light => "sun",
            Theme::Dark => "moon",
            Theme::Contrast => "contrast",
        }
    }

    /// Parse a key back into a Theme. Unknown keys become Auto.
    pub fn from_key(key: &str) -> Theme {
        match key {
            "light" => Theme::Light,
            "dark" => Theme::Dark,
            "contrast" => Theme::Contrast,
            _ => Theme::Auto,
        }
    }
}

/// The theme the page is showing, read from data-theme on <html>.
#[cfg(feature = "hydrate")]
pub fn current() -> Theme {
    document()
        .document_element()
        .and_then(|root| root.get_attribute("data-theme"))
        .map(|key| Theme::from_key(&key))
        .unwrap_or_default()
}

/// Shows the theme on <html> and keeps the choice in localStorage.
#[cfg(feature = "hydrate")]
pub fn apply(theme: Theme) {
    if let Some(root) = document().document_element() {
        let _ = match theme {
            Theme::Auto => root.remove_attribute("data-theme"),
            _ => root.set_attribute("data-theme", theme.key()),
        };
    }
    // why: localStorage throws when the browser blocks storage; the theme still shows for this visit
    if let Ok(Some(storage)) = window().local_storage() {
        let _ = storage.set_item("theme", theme.key());
    }
}

/// Puts the keyboard focus on the theme the menu has checked.
#[cfg(feature = "hydrate")]
pub fn focus_checked_item() {
    if let Ok(Some(item)) = document().query_selector("#theme-menu [aria-checked=\"true\"]") {
        focus(item);
    }
}

/// Moves the focus to the next menu item, or to the previous one, wrapping at the ends.
#[cfg(feature = "hydrate")]
pub fn move_focus(forward: bool) {
    let Some(current) = document().active_element() else {
        return;
    };
    let Some(menu) = current.parent_element() else {
        return;
    };
    let next = if forward {
        current
            .next_element_sibling()
            .or_else(|| menu.first_element_child())
    } else {
        current
            .previous_element_sibling()
            .or_else(|| menu.last_element_child())
    };
    if let Some(item) = next {
        focus(item);
    }
}

#[cfg(feature = "hydrate")]
fn focus(element: Element) {
    if let Ok(element) = element.dyn_into::<HtmlElement>() {
        let _ = element.focus();
    }
}

// why: the server never runs event handlers, but the view that names them compiles there too
#[cfg(not(feature = "hydrate"))]
pub fn focus_checked_item() {}
#[cfg(not(feature = "hydrate"))]
pub fn move_focus(_forward: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_theme_keys_round_trip() {
        for theme in Theme::ALL {
            assert_eq!(
                Theme::from_key(theme.key()),
                theme,
                "round trip for {:?}",
                theme
            );
            if theme != Theme::Auto {
                let key_in_quotes = format!("'{}'", theme.key());
                assert!(
                    EARLY_SCRIPT.contains(&key_in_quotes),
                    "EARLY_SCRIPT must contain {}",
                    key_in_quotes
                );
            }
        }
    }

    #[test]
    fn test_unknown_key_is_auto() {
        assert_eq!(Theme::from_key(""), Theme::Auto);
        assert_eq!(Theme::from_key("purple"), Theme::Auto);
        assert_eq!(Theme::from_key("LIGHT"), Theme::Auto);
    }
}
