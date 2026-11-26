extern crate proc_macro;

use proc_macro::TokenStream;
use quote::quote;
use syn::{DataStruct, DeriveInput, parse_macro_input};

#[proc_macro_derive(Encode)]
pub fn encode(item: TokenStream) -> TokenStream {
    let stream = parse_macro_input!(item as DeriveInput);

    let name = stream.ident;
    let mut generics = stream.generics;

    for param in generics.type_params_mut() {
        param.bounds.push(syn::parse_quote!(Encode))
    }
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

    match stream.data {
        syn::Data::Struct(syn::DataStruct { fields, .. }) => {
            let mut encode_collection = Vec::new();
            let mut decode_collection = Vec::new();

            let mut size_collection = Vec::new();
            for (field, ident) in fields.iter().zip(fields.members()) {
                let ty = &field.ty;

                size_collection.push(quote! {<#ty as Encode>::ENCODE_SIZE});
                encode_collection.push(quote! {self.#ident.encode(writer)?;});
                decode_collection.push(quote! {#ident: <#ty as Encode>::decode(reader)?,});
            }
            let implementation = quote! {
                impl #impl_generics Encode for #name #ty_generics {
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
                    ) -> Result<Self>
                    where Self:Sized
                    {

                        Ok(Self{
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
