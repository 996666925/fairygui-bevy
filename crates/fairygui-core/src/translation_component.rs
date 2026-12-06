//! TranslationHelper's component field traversal. The package remains immutable;
//! only this construction's copy of its string table is patched.
use std::collections::HashMap;

use crate::{
    binary::{ByteBuffer, StringTable},
    error::Result,
    package::ObjectType,
};

pub(crate) fn localized_strings(
    mut buffer: ByteBuffer<'_>,
    original: &StringTable,
    translations: &HashMap<String, String>,
) -> Result<StringTable> {
    let mut table = original.clone();
    if !buffer.seek(0, 2)? {
        return Ok(table);
    }
    let count = buffer.read_i16()?.max(0);
    for _ in 0..count {
        let length = buffer.read_u16()? as usize;
        let start = buffer.position();
        let end = start
            .checked_add(length)
            .filter(|&end| end <= buffer.total_len())
            .ok_or_else(|| {
                crate::error::Error::invalid_data(
                    start,
                    "translation child record exceeds component",
                )
            })?;
        if !buffer.seek(start, 0)? {
            buffer.set_position(end);
            continue;
        }
        let base_type = ObjectType::from_code(buffer.read_u8()?);
        buffer.skip(4); // resource and package IDs
        let id = buffer.read_s(original)?.unwrap_or_default();
        let mut kind = base_type;
        if base_type == ObjectType::Component && buffer.seek(start, 6)? {
            kind = ObjectType::from_code(buffer.read_u8()?);
        }
        if buffer.seek(start, 1)? {
            patch(&mut buffer, &mut table, translations, &format!("{id}-tips"))?;
        }
        if buffer.seek(start, 2)? {
            let gears = buffer.read_i16()?.max(0);
            for _ in 0..gears {
                let length = i32::from(buffer.read_i16()?);
                let next = buffer.resolve_relative(length)?;
                if buffer.read_u8()? == 6 {
                    buffer.skip(2); // controller
                    let values = buffer.read_i16()?.max(0);
                    for index in 0..values {
                        if buffer.read_s(original)?.is_some() {
                            patch(
                                &mut buffer,
                                &mut table,
                                translations,
                                &format!("{id}-texts_{index}"),
                            )?;
                        }
                    }
                    if buffer.read_bool()? {
                        patch(
                            &mut buffer,
                            &mut table,
                            translations,
                            &format!("{id}-texts_def"),
                        )?;
                    }
                }
                buffer.set_position(next);
            }
        }
        if base_type == ObjectType::Component && buffer.version() >= 2 && buffer.seek(start, 4)? {
            buffer.skip(2); // page controller
            let controllers = buffer.read_u16()? as usize;
            buffer.skip(controllers * 4);
            let properties = buffer.read_u16()?;
            for _ in 0..properties {
                let target = buffer.read_s(original)?.unwrap_or_default();
                if buffer.read_u16()? == 0 {
                    patch(
                        &mut buffer,
                        &mut table,
                        translations,
                        &format!("{id}-cp-{target}"),
                    )?;
                } else {
                    buffer.skip(2);
                }
            }
        }
        match kind {
            ObjectType::Text | ObjectType::RichText | ObjectType::InputText => {
                if buffer.seek(start, 6)? {
                    patch(&mut buffer, &mut table, translations, &id)?;
                }
                if buffer.seek(start, 4)? {
                    patch(
                        &mut buffer,
                        &mut table,
                        translations,
                        &format!("{id}-prompt"),
                    )?;
                }
            }
            ObjectType::List | ObjectType::Tree => {
                if buffer.seek(start, 8)? {
                    buffer.skip(2); // default item
                    let items = buffer.read_u16()?;
                    for index in 0..items {
                        let length = i32::from(buffer.read_u16()?);
                        let next = buffer.resolve_relative(length)?;
                        buffer.skip(2); // URL
                        if kind == ObjectType::Tree {
                            buffer.skip(2);
                        }
                        patch(
                            &mut buffer,
                            &mut table,
                            translations,
                            &format!("{id}-{index}"),
                        )?;
                        patch(
                            &mut buffer,
                            &mut table,
                            translations,
                            &format!("{id}-{index}-0"),
                        )?;
                        if buffer.version() >= 2 {
                            buffer.skip(6); // icon, selected icon, name
                            let controllers = buffer.read_u16()? as usize;
                            buffer.skip(controllers * 4);
                            let properties = buffer.read_u16()?;
                            for _ in 0..properties {
                                let target = buffer.read_s(original)?.unwrap_or_default();
                                if buffer.read_u16()? == 0 {
                                    patch(
                                        &mut buffer,
                                        &mut table,
                                        translations,
                                        &format!("{id}-{index}-{target}"),
                                    )?;
                                } else {
                                    buffer.skip(2);
                                }
                            }
                        }
                        buffer.set_position(next);
                    }
                }
            }
            ObjectType::Label => {
                if buffer.seek(start, 6)? && ObjectType::from_code(buffer.read_u8()?) == kind {
                    patch(&mut buffer, &mut table, translations, &id)?;
                    buffer.skip(2); // icon
                    if buffer.read_bool()? {
                        buffer.skip(4);
                    }
                    buffer.skip(4); // font size
                    if buffer.read_bool()? {
                        patch(
                            &mut buffer,
                            &mut table,
                            translations,
                            &format!("{id}-prompt"),
                        )?;
                    }
                }
            }
            ObjectType::Button => {
                if buffer.seek(start, 6)? && ObjectType::from_code(buffer.read_u8()?) == kind {
                    patch(&mut buffer, &mut table, translations, &id)?;
                    patch(&mut buffer, &mut table, translations, &format!("{id}-0"))?;
                }
            }
            ObjectType::ComboBox => {
                if buffer.seek(start, 6)? && ObjectType::from_code(buffer.read_u8()?) == kind {
                    let items = buffer.read_i16()?.max(0);
                    for index in 0..items {
                        let length = i32::from(buffer.read_i16()?);
                        let next = buffer.resolve_relative(length)?;
                        patch(
                            &mut buffer,
                            &mut table,
                            translations,
                            &format!("{id}-{index}"),
                        )?;
                        buffer.set_position(next);
                    }
                    patch(&mut buffer, &mut table, translations, &id)?;
                }
            }
            _ => {}
        }
        buffer.set_position(end);
    }
    Ok(table)
}

fn patch(
    buffer: &mut ByteBuffer<'_>,
    table: &mut StringTable,
    translations: &HashMap<String, String>,
    key: &str,
) -> Result<()> {
    let index = buffer.read_u16()?;
    if index != 65534
        && index != 65533
        && let Some(value) = translations.get(key)
    {
        table.set(index as usize, Some(value.clone()));
    }
    Ok(())
}
