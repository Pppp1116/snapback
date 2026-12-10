extern crate proc_macro;

use proc_macro::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields, parse_macro_input, parse_quote};

#[proc_macro_derive(Encode)]
pub fn encode(item: TokenStream) -> TokenStream {
    let stream = parse_macro_input!(item as DeriveInput);

    let name = stream.ident;
    let mut generics = stream.generics;

    match stream.data {
        Data::Struct(data) => {
            let fields = data.fields;

            let mut encode_collection = Vec::new();
            let mut decode_collection = Vec::new();
            let mut size_collection = Vec::new();

            for (field, ident) in fields.iter().zip(fields.members()) {
                let ty = &field.ty;

                generics
                    .make_where_clause()
                    .predicates
                    .push(parse_quote!(#ty: Encode));

                size_collection.push(quote! {
                    <#ty as Encode>::ENCODE_SIZE
                });

                encode_collection.push(quote! {
                    self.#ident.encode(writer)?;
                });

                decode_collection.push(quote! {
                    #ident: <#ty as Encode>::decode(reader)?,
                });
            }

            let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

            let implementation = quote! {
                impl #impl_generics Encode for #name #ty_generics
                    #where_clause
                {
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
                    where
                        Self: Sized,
                    {
                        Ok(Self {
                            #(#decode_collection)*
                        })
                    }
                }
            };

            implementation.into()
        }

        Data::Enum(data) => {
            let mut encode_arms = Vec::new();
            let mut decode_arms = Vec::new();

            for (tag, variant) in data.variants.iter().enumerate() {
                let ident = &variant.ident;
                let tag = tag as u64;
                let fields = &variant.fields;
                let bindings: Vec<_> = (0..fields.len())
                    .map(|index| quote::format_ident!("field_{index}"))
                    .collect();
                let members: Vec<_> = fields.members().collect();
                let types: Vec<_> = fields.iter().map(|field| &field.ty).collect();
                for ty in &types {
                    generics
                        .make_where_clause()
                        .predicates
                        .push(parse_quote!(#ty: Encode));
                }

                let pattern = match fields {
                    Fields::Named(_) => quote!(Self::#ident { #(#members: ref #bindings),* }),
                    Fields::Unnamed(_) => quote!(Self::#ident(#(ref #bindings),*)),
                    Fields::Unit => quote!(Self::#ident),
                };
                let values = types
                    .iter()
                    .map(|ty| quote!(<#ty as Encode>::decode(reader)?));
                let decoded = match fields {
                    Fields::Named(_) => quote!(Self::#ident { #(#members: #values),* }),
                    Fields::Unnamed(_) => quote!(Self::#ident(#(#values),*)),
                    Fields::Unit => quote!(Self::#ident),
                };

                encode_arms.push(quote! {
                    #pattern => {
                        #tag.encode(writer)?;
                        #(#bindings.encode(writer)?;)*
                        Ok(())
                    }
                });
                decode_arms.push(quote!(#tag => Ok(#decoded)));
            }

            let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
            quote! {
                impl #impl_generics Encode for #name #ty_generics #where_clause {
                    const ENCODE_SIZE: Option<usize> = None;

                    fn encode<W: std::io::Write>(&self, writer: &mut W) -> Result<()> {
                        match *self {
                            #(#encode_arms,)*
                        }
                    }

                    fn decode<R: std::io::Read>(reader: &mut R) -> Result<Self> {
                        match u64::decode(reader)? {
                            #(#decode_arms,)*
                            _ => Err(std::io::Error::from(std::io::ErrorKind::InvalidData).into()),
                        }
                    }
                }
            }
            .into()
        }
        _ => syn::Error::new_spanned(&name, "Encode can only be derived for structs and enums")
            .to_compile_error()
            .into(),
    }
}
