use proc_macro2::TokenStream as TokenStream2;
use syn::{Data, DeriveInput, Fields};

pub fn derive(input: TokenStream2) -> syn::Result<TokenStream2> {
    let input: DeriveInput = syn::parse2(input)?;

    let Data::Struct(data) = &input.data
    else {
        return Err(syn::Error::new_spanned(
            &input,
            "CommandsRegister can only be derived for structs with named fields"
        ));
    };

    let Fields::Named(_fields) = &data.fields
    else {
        return Err(syn::Error::new_spanned(&input, "CommandsRegister requires named fields"));
    };

    Ok(TokenStream2::new())
}
