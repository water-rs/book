#![allow(dead_code)]

/// Reusable snippets that back the code blocks in the book.
///
/// These functions mirror the counter and greeting the getting-started
/// chapters build, so the compiler enforces that the patterns they teach stay
/// in sync with the pinned `waterui` submodule. If a chapter changes one of
/// these patterns, update the source here and the chapter together.
pub mod examples {
    use waterui::prelude::*;

    /// A simple counter view showcasing typed bindings, derived signals, and
    /// `.state(...)` handler injection.
    pub fn counter_view() -> impl View {
        let count = Binding::i32(0);
        let doubled = count.map(|value| value * 2);

        vstack((
            text!("Count: {count}").headline(),
            text!("Doubled: {doubled}"),
            hstack((
                button("Increment")
                    .bordered_prominent()
                    .action(|State(c): State<Binding<i32>>| *c.get_mut() += 1)
                    .state(&count),
                button("Reset")
                    .bordered()
                    .action(|State(c): State<Binding<i32>>| c.set(0))
                    .state(&count),
            ))
            .spacing(8.0),
        ))
        .spacing(12.0)
        .padding()
    }

    /// Formats a greeting using the `text!` macro and a reactive name binding.
    pub fn greeting(name: &str) -> impl View + use<> {
        let name = Binding::container(Str::from(name.to_owned()));
        text!("Hello, {name}!")
    }

    /// Canonical WaterUI 0.6 application entry point declaring one window.
    pub fn app(env: Environment) -> App<impl Windows> {
        App::new(env).window(Window::new("Counter", counter_view))
    }
}

#[cfg(test)]
mod tests {
    use super::examples;
    use waterui::{Binding, Signal, View};
    use waterui_testing::{Role, SemanticApp};

    #[test]
    fn binding_updates_propagate() {
        let counter = Binding::i32(0);
        counter.set(5);
        assert_eq!(counter.snapshot(), 5);
    }

    fn greeting_view() -> impl View {
        examples::greeting("World")
    }

    #[waterui::test(greeting_view)]
    fn greeting_renders_reactive_text(app: &mut SemanticApp) {
        app.query()
            .role(Role::LABEL)
            .label("Hello, World!")
            .assert_exists();
    }

    #[waterui::test(examples::counter_view)]
    fn counter_increments_and_resets(app: &mut SemanticApp) {
        app.query()
            .role(Role::LABEL)
            .label("Count: 0")
            .assert_exists();
        app.query()
            .role(Role::LABEL)
            .label("Doubled: 0")
            .assert_exists();

        app.query().role(Role::BUTTON).label("Increment").tap();
        app.query()
            .role(Role::LABEL)
            .label("Count: 1")
            .assert_exists();
        app.query()
            .role(Role::LABEL)
            .label("Doubled: 2")
            .assert_exists();

        app.query().role(Role::BUTTON).label("Reset").tap();
        app.query()
            .role(Role::LABEL)
            .label("Count: 0")
            .assert_exists();
    }
}
