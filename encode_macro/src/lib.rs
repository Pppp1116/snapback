extern crate proc_macro;

use proc_macro::{TokenStream, quote};
use quote::quote;
use syn::{DataStruct, DeriveInput, parse_macro_input};

#[proc_macro_derive(IntoStringHashMap)]
pub fn encode(item: TokenStream) -> TokenStream {
    let stream = parse_macro_input!(item as DeriveInput);

    let name = stream.ident;
    match stream.data {
        syn::Data::Struct(syn::DataStruct { fields, .. }) => {
            let mut encode_collection = Vec::new();
            let mut decode_collection = Vec::new();

            let mut size_collection = Vec::new();
            for field in fields {
                let ident = field.ident.unwrap();
                let ty = field.ty;

                size_collection.push(quote! {<#ty as Encode>::ENCODE_SIZE});
                encode_collection.push(quote! {self.#ident.encode(writer)?;});
                decode_collection.push(quote! {#ident: <#ty as Encode>::decode(reader)?,});
            }
            let implementation = quote! {
                impl Encode for #name {
                    const ENCODE_SIZE: Option<usize> = {
                        let mut total = Some(0usize);

                        #(
                            total = match (total, #size_collection) {
                                (Some(a), Some(b)) => a.checked_add(b),
                                _ => None,
                            };
                        )*

                        total
                    };

                    fn encode<W: std::io::Write>(
                        &self,
                        writer: &mut W,
                    ) -> Result<()> {
                        #(#encode_collection)*
                        Ok(())
                    }

                    fn decode<R: std::io::Read>(
                        reader: &mut R,
                    ) -> Result<Self> {
                        Ok(Self {
                            #(#decode_collection)*
                        })
                    }
                }
            };
            return implementation.into();
        }

        _ => {
            return quote! {
                compiler_error!("Not supported")
            }
            .into();
        }
    }
}
