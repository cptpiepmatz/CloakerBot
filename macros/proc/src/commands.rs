use std::fmt;

use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::{format_ident, quote};
use syn::{Data, DataStruct, DeriveInput, Field, Fields};

pub fn derive(input: TokenStream2) -> syn::Result<TokenStream2> {
    let DeriveInput { vis, ident, data, .. } = syn::parse2(input)?;

    let Data::Struct(DataStruct { fields: Fields::Named(fields), .. }) = data
    else {
        return Err(syn::Error::new(
            Span::call_site(),
            "`Commands` can only be derived for structs with named fields"
        ));
    };

    for Field { ident, .. } in fields.named.iter() {
        if let Some(ident) = ident {
            let reserved = ["command", "commands", "missing"];
            if reserved.contains(&ident.to_string().as_str()) {
                let mut reserved = Vec::from(reserved);
                let last = reserved.pop().expect("not empty");
                let second_last = reserved.pop().expect("at least 2");
                return Err(syn::Error::new_spanned(
                    ident,
                    fmt::from_fn(|f| {
                        write!(
                            f,
                            "used reserved field name, fields of `macros::Commands` may not use: "
                        )?;
                        for item in reserved.iter() {
                            write!(f, "`{item}`, ")?;
                        }
                        write!(f, "`{second_last}`")?;
                        write!(f, " or `{}`", last)
                    })
                ));
            }
        }
    }

    let assert_commands = fields.named.iter().map(|field| {
        let Field { ident, ty, .. } = field;
        let ident = ident.as_ref().expect("is named; has ident");
        let ident = format_ident!("_{ident}");
        quote!(let #ident = assert_command::<#ty>;)
    });
    let assert_commands = quote! {
        const _: () = {
            fn assert_command<C: ::infra::discord::command::Command>() {}
            #(#assert_commands)*
        };
    };

    let register_ident = format_ident!("{ident}Register");
    let register_fields = fields.named.iter().map(|field| {
        let Field { vis, ident, .. } = field;
        let ident = ident.as_ref().expect("is named; has ident");
        quote!(#vis #ident: ::twilight_model::application::command::Command)
    });
    let register_struct = quote! {
        #vis struct #register_ident {
            #(#register_fields),*
        }
    };

    let register_build_commands = fields.named.iter().map(|field| {
        let Field { ty, .. } = field;
        quote!(#ty::build_twilight_command())
    });
    let register_let_fields = fields.named.iter().map(|field| {
        let ident = field.ident.clone().expect("is named; has ident");
        quote!(let mut #ident = None;)
    });
    let register_match_arms = fields.named.iter().map(|field| {
        let Field { ident, ty, .. } = field;
        let ident = ident.as_ref().expect("is named; has ident");
        quote!((#ty::NAME, #ty::COMMAND_TYPE) => #ident = Some(command))
    });
    let register_some_fields = fields.named.iter().map(|field| {
        let ident = field.ident.as_ref().expect("is named; has ident");
        quote!(Some(#ident))
    });
    let register_fields =
        fields.named.iter().map(|field| field.ident.as_ref().expect("is named; has ident"));
    let register_fields = quote!(#(#register_fields,)*);
    let register_missing = fields.named.iter().map(|field| {
        let Field { ident, ty, .. } = field;
        let ident = ident.as_ref().expect("is named; has ident");
        quote!(#ident.is_none().then(#ty::build_twilight_command))
    });
    let register_impl = quote! {
        impl #register_ident {
            #vis async fn register(
                interaction_client: ::twilight_http::client::InteractionClient<'_>
            ) -> Result<Self, ::infra::discord::command::RegisterCommandsError> {
                use ::infra::discord::command::{RegisterCommandsError, Command as _};
                use ::twilight_model::application::command::Command;

                let commands = interaction_client
                    .set_global_commands(&[#(#register_build_commands),*])
                    .await?
                    .models()
                    .await?;

                #(#register_let_fields)*

                for command in commands {
                    let Command { name, id, kind, .. } = &command;
                    assert!(id.is_some(), "registered command {name:?} had no id");
                    match (name.as_str(), *kind) {
                        #(#register_match_arms,)*
                        _ => return Err(RegisterCommandsError::UnknownCommand(command))
                    }
                }

                match (#register_fields) {
                    (#(#register_some_fields,)*) => Ok(Self {
                        #register_fields
                    }),
                    (#register_fields) => {
                        let missing = [#(#register_missing),*]
                            .into_iter()
                            .flatten()
                            .collect();

                        Err(RegisterCommandsError::MissingRegistries(missing))
                    }
                }
            }
        }
    };

    let mentions_ident = format_ident!("{ident}Mentions");
    let mentions_fields = fields.named.iter().map(|field| {
        let Field { vis, ident, .. } = field;
        let ident = ident.as_ref().expect("is named; has ident");
        quote!(#vis #ident: ::twilight_mention::fmt::MentionFormat<::twilight_mention::fmt::CommandMention>)
    });
    let mentions_struct = quote! {
        #vis struct #mentions_ident {
            #(#mentions_fields),*
        }
    };

    let mentions_from_fields = fields.named.iter().map(|field| {
        let ident = field.ident.as_ref().expect("is named; has ident");
        quote! {
            #ident: ::twilight_mention::fmt::CommandMention::Command {
                id: value.#ident.id.expect_report(::std::format!(
                    "registered command {:?} had no id", value.#ident.name
                )),
                name: value.#ident.name.clone()
            }.mention()
        }
    });
    let mentions_from_impl = quote! {
        impl<'r> ::std::convert::From<&'r #register_ident> for #mentions_ident {
            fn from(value: &'r #register_ident) -> Self {
                use ::infra::diagnostics::panic::ExpectReport;
                use ::twilight_mention::Mention as _;

                Self {
                    #(#mentions_from_fields),*
                }
            }
        }
    };

    Ok(quote! {
        #assert_commands
        #register_struct
        #register_impl
        #mentions_struct
        #mentions_from_impl
    })
}
