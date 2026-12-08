/// Forwards bot handlers with explicit awaiting and error propagation, then
/// returns `Ok(())`.
#[macro_export]
macro_rules! forward_bot_event_handlers {
    () => {};
    (
        async fn $method:ident(&$receiver:ident $(, $param:ident: $ty:ty)* $(,)?)
            -> $error:ty => $call:expr;
        $($rest:tt)*
    ) => {
        async fn $method(&$receiver, $($param: $ty),*) -> ::core::result::Result<(), $error> {
            $call;
            ::core::result::Result::Ok(())
        }
        $crate::forward_bot_event_handlers! { $($rest)* }
    };
    (
        async fn $method:ident($($param:ident: $ty:ty),* $(,)?)
            -> $error:ty => $call:expr;
        $($rest:tt)*
    ) => {
        $crate::forward_bot_event_handlers! {
            async fn $method(&self $(, $param: $ty)*) -> $error => $call;
            $($rest)*
        }
    };
}
