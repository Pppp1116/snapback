extern crate proc_macro;

use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Fields, parse_macro_input, parse_quote};

#[proc_macro_derive(Encode)]
pub fn encode(item: TokenStream) -> TokenStream {
    let stream = parse_macro_input!(item as DeriveInput);

    expand(stream).unwrap_or_else(|err| err.to_compile_error().into())
}

fn expand(stream: DeriveInput) -> syn::Result<TokenStream> {
    let name = stream.ident;
    let mut generics = stream.generics;

    for param in generics.type_params_mut() {
        param.bounds.push(parse_quote!(Encode));
    }

    let size_of = |fields: &Fields| {
        let types = fields.iter().map(|field| &field.ty);

        quote! {{
            let mut total = Some(0usize);

            #(
                total = match (total, <#types as Encode>::ENCODE_SIZE) {
                    (Some(a), Some(b)) => a.checked_add(b),
                    _ => None,
                };
            )*

            total
        }}
    };

    let (size, encode, decode) = match stream.data {
        Data::Struct(data) => {
            let names: Vec<_> = data.fields.members().collect();

            let types: Vec<_> = data.fields.iter().map(|field| &field.ty).collect();

            (
                size_of(&data.fields),
                quote! {
                    #(
                        <#types as Encode>::encode(&self.#names, writer)?;
                    )*
                    Ok(())
                },
                quote! {
                    Ok(Self {
                        #(
                            #names: <#types as Encode>::decode(reader)?,
                        )*
                    })
                },
            )
        }

        Data::Enum(data) => {
            let mut encode_arms = Vec::new();
            let mut decode_arms = Vec::new();
            let mut variant_sizes = Vec::new();

            for (index, variant) in data.variants.iter().enumerate() {
                let ident = &variant.ident;

                let tag = u32::try_from(index)
                    .map_err(|_| syn::Error::new_spanned(variant, "Too many variants"))?;

                let names: Vec<_> = variant.fields.members().collect();

                let types: Vec<_> = variant.fields.iter().map(|field| &field.ty).collect();

                let bindings: Vec<_> = (0..names.len())
                    .map(|i| format_ident!("__field_{i}"))
                    .collect();

                variant_sizes.push(size_of(&variant.fields));

                encode_arms.push(quote! {
                    Self::#ident { #(#names: #bindings),* } => {
                        <u32 as Encode>::encode(&#tag, writer)?;

                        #(
                            <#types as Encode>::encode(#bindings, writer)?;
                        )*

                        Ok(())
                    }
                });

                decode_arms.push(quote! {
                    #tag => Ok(Self::#ident {
                        #(
                            #names: <#types as Encode>::decode(reader)?,
                        )*
                    }),
                });
            }

            let mut sizes = variant_sizes.into_iter();

            let size = match sizes.next() {
                Some(first) => quote! {{
                    let mut size = #first;

                    #(
                        size = match (size, #sizes) {
                            (Some(a), Some(b)) if a == b => Some(a),
                            _ => None,
                        };
                    )*

                    match (size, <u32 as Encode>::ENCODE_SIZE) {
                        (Some(a), Some(b)) => a.checked_add(b),
                        _ => None,
                    }
                }},

                None => quote!(None),
            };

            let encode = if encode_arms.is_empty() {
                quote! { match *self {} }
            } else {
                quote! {
                    match self {
                        #(#encode_arms),*
                    }
                }
            };

            let decode = quote! {
                match <u32 as Encode>::decode(reader)? {
                    #(#decode_arms)*
                    _ => Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "Invalid enum variant",
                    ).into()),
                }
            };

            (size, encode, decode)
        }

        Data::Union(_) => {
            return Err(syn::Error::new_spanned(
                &name,
                "Encode cannot be derived for unions",
            ));
        }
    };

    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

    Ok(quote! {
        impl #impl_generics Encode for #name #ty_generics
            #where_clause
        {
            const ENCODE_SIZE: Option<usize> = #size;

            fn encode<__EncodeW: std::io::Write>(
                &self,
                writer: &mut __EncodeW,
            ) -> Result<()> {
                #encode
            }

            fn decode<__EncodeR: std::io::Read>(
                reader: &mut __EncodeR,
            ) -> Result<Self>
            where
                Self: Sized,
            {
                #decode
            }
        }
    }
    .into())
}
