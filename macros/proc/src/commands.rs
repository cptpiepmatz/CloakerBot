use std::fmt;

use heck::ToUpperCamelCase;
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
            let reserved = [
                "command",
                "commands",
                "missing",
                "name",
                "id",
                "kind",
                "interaction_client",
                "assert_command"
            ];
            if reserved.contains(&ident.to_string().trim_start_matches("r#")) {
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
        quote!(#vis #ident: ::infra::discord::command::RegisteredCommand)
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
        quote! {
            (#ty::NAME, #ty::COMMAND_TYPE) => #ident = Some(
                RegisteredCommand::try_from(command)
                    .expect_report("registered command had no id")
            )
        }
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
                use ::infra::diagnostics::panic::ExpectReport;
                use ::infra::discord::command::{RegisteredCommand, RegisterCommandsError, Command as _};
                use ::twilight_model::application::command::Command;

                let commands = interaction_client
                    .set_global_commands(&[#(#register_build_commands),*])
                    .await?
                    .models()
                    .await?;

                #(#register_let_fields)*

                for command in commands {
                    let Command { name, kind, .. } = &command;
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

    let parse_error_ident = format_ident!("{ident}ParseError");
    let parse_error_variants = fields.named.iter().map(|field| {
        let Field { ident, ty, .. } = field;
        let ident = ident.as_ref().expect("is named; has ident");
        let variant = format_ident!("{}", ident.to_string().to_upper_camel_case());
        quote!(#variant(<#ty as ::infra::discord::command::Command>::ParseError))
    });
    let parse_error_enum = quote! {
        #[derive(Debug)]
        #vis enum #parse_error_ident {
            #(#parse_error_variants),*
        }
    };

    let action_error_ident = format_ident!("{ident}ActionError");
    let action_error_variants = fields.named.iter().map(|field| {
        let Field { ident, ty, .. } = field;
        let ident = ident.as_ref().expect("is named; has ident");
        let variant = format_ident!("{}", ident.to_string().to_upper_camel_case());
        quote!(#variant(<#ty as ::infra::discord::command::Command>::ActionError))
    });
    let action_error_enum = quote! {
        #[derive(Debug)]
        #vis enum #action_error_ident {
            #(#action_error_variants),*
        }
    };

    let dispatch_error_ident = format_ident!("{ident}DispatchError");
    let dispatch_error_enum = quote! {
        #[derive(Debug)]
        #vis enum #dispatch_error_ident {
            UnknownCommand {
                name: String,
                kind: ::twilight_model::application::command::CommandType
            },
            Parse(#parse_error_ident),
            Action(#action_error_ident)
        }
    };

    let handle_application_command_match_arms = fields.named.iter().map(|field| {
        let Field { ty, ident, .. } = field;
        let ident = ident.as_ref().expect("is named; has ident");
        let variant = format_ident!("{}", ident.to_string().to_upper_camel_case());
        quote! {
            (#ty::NAME, #ty::COMMAND_TYPE) => {
                #ty::parse_data(data)
                    .map_err(#parse_error_ident::#variant)
                    .map_err(#dispatch_error_ident::Parse)?
                    .action(interaction)
                    .await
                    .map_err(#action_error_ident::#variant)
                    .map_err(#dispatch_error_ident::Action)
            }
        }
    });
    let handle_application_command_impl = quote! {
        impl #ident {
            #vis async fn handle_application_command(
                interaction: ::twilight_model::application::interaction::Interaction,
                data: ::twilight_model::application::interaction::application_command::CommandData,
            ) -> Result<(), #dispatch_error_ident> {
                use ::infra::discord::command::Command;

                match (data.name.as_str(), data.kind) {
                    #(#handle_application_command_match_arms)*
                    _ => Err(#dispatch_error_ident::UnknownCommand {
                        name: data.name,
                        kind: data.kind,
                    })
                }
            }
        }
    };

    Ok(quote! {
        #assert_commands
        #register_struct
        #register_impl
        #parse_error_enum
        #action_error_enum
        #dispatch_error_enum
        #handle_application_command_impl
    })
}
