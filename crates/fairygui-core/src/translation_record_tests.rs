use super::*;
use crate::binary::{ByteBuffer, StringTable};

fn word(value: u16) -> Vec<u8> {
    value.to_be_bytes().to_vec()
}
fn field(table: &mut StringTable, text: &str) -> Vec<u8> {
    let index = table.len() as u16;
    table.push(Some(text.into()));
    word(index)
}
fn indexed(blocks: Vec<Vec<u8>>) -> Vec<u8> {
    let header = 2 + blocks.len() * 2;
    let mut bytes = vec![blocks.len() as u8, 1];
    let mut offset = header;
    for block in &blocks {
        bytes.extend(word(if block.is_empty() { 0 } else { offset as u16 }));
        offset += block.len();
    }
    for block in blocks {
        bytes.extend(block);
    }
    bytes
}
fn record(bytes: Vec<u8>) -> Vec<u8> {
    let mut result = word(bytes.len() as u16);
    result.extend(bytes);
    result
}
fn child(table: &mut StringTable, id: &str, kind: u8) -> Vec<Vec<u8>> {
    let mut blocks = vec![vec![]; 9];
    blocks[0] = vec![kind];
    blocks[0].extend(word(65534));
    blocks[0].extend(word(65534));
    blocks[0].extend(field(table, id));
    blocks
}

#[test]
fn native_record_fields_cover_gears_tooltips_labels_list_tree_and_component_overrides() {
    let mut strings = StringTable::new();
    let mut expected = HashMap::new();
    let mut translations = HashMap::new();
    let mut text = |key: &str, original: &str| {
        let index = strings.len();
        let value = format!("translated {key}");
        translations.insert(key.to_owned(), value.clone());
        expected.insert(index, value);
        field(&mut strings, original)
    };
    // Keep a distinct index for every localizable field, as an editor export does.
    let hint = text("input-tips", "Hint");
    let content = text("input", "Content");
    let prompt = text("input-prompt", "Prompt");
    let gear = text("input-texts_0", "Page text");
    let fallback = text("input-texts_def", "Fallback");
    let label_title = text("label", "Label");
    let label_prompt = text("label-prompt", "Label prompt");
    let button_title = text("button", "Button");
    let button_selected = text("button-0", "Selected");
    let combo_item = text("combo-0", "Choice");
    let combo_title = text("combo", "Combo title");
    let cp = text("component-cp-title", "Nested title");
    let mut row_fields = Vec::new();
    for id in ["list", "tree"] {
        row_fields.push((
            text(&format!("{id}-0"), "Row"),
            text(&format!("{id}-0-0"), "Selected row"),
            text(&format!("{id}-0-title"), "Row title"),
        ));
    }
    let page = field(&mut strings, "0");
    let target = field(&mut strings, "title");
    let untouched_index = strings.len();
    let untouched = field(&mut strings, "Icon URL");
    let null = word(65534);
    let mut children = Vec::new();
    let mut input = child(&mut strings, "input", 8);
    input[1] = hint;
    input[4] = prompt;
    input[6] = content;
    let mut values = vec![6];
    values.extend(word(0));
    values.extend(word(2));
    values.extend(page);
    values.extend(gear);
    values.extend(null.clone()); // a null page has no value field
    values.push(1);
    values.extend(fallback);
    input[2] = word(1);
    input[2].extend(record(values));
    children.push(indexed(input));
    let mut label = child(&mut strings, "label", 9);
    label[6] = vec![11];
    label[6].extend(label_title);
    label[6].extend(untouched);
    label[6].push(0);
    label[6].extend([0; 4]);
    label[6].push(1);
    label[6].extend(label_prompt);
    children.push(indexed(label));
    let mut button = child(&mut strings, "button", 9);
    button[6] = vec![12];
    button[6].extend(button_title);
    button[6].extend(button_selected);
    children.push(indexed(button));
    let mut combo = child(&mut strings, "combo", 9);
    combo[6] = vec![13];
    combo[6].extend(word(1));
    combo[6].extend(record(combo_item));
    combo[6].extend(combo_title);
    children.push(indexed(combo));
    let mut component = child(&mut strings, "component", 9);
    component[4] = word(65535);
    component[4].extend(word(0));
    component[4].extend(word(1));
    component[4].extend(target.clone());
    component[4].extend(word(0));
    component[4].extend(cp);
    children.push(indexed(component));
    for ((id, kind), (title, selected, override_text)) in
        [("list", 10), ("tree", 17)].into_iter().zip(row_fields)
    {
        let mut blocks = child(&mut strings, id, kind);
        let mut row = null.clone();
        if kind == 17 {
            row.extend([1, 0]);
        }
        row.extend(title);
        row.extend(selected);
        row.extend(null.clone());
        row.extend(null.clone());
        row.extend(null.clone());
        row.extend(word(1));
        row.extend([0; 4]);
        row.extend(word(1));
        row.extend(target.clone());
        row.extend(word(0));
        row.extend(override_text);
        blocks[8] = null.clone();
        blocks[8].extend(word(1));
        blocks[8].extend(record(row));
        children.push(indexed(blocks));
    }
    let mut records = word(children.len() as u16);
    for c in children {
        records.extend(record(c));
    }
    let bytes = indexed(vec![vec![], vec![], records]);
    let mut buffer = ByteBuffer::new(&bytes);
    buffer.set_version(2);
    let translated = localized_strings(buffer, &strings, &translations).unwrap();
    for (index, expected) in expected {
        assert_eq!(translated.get(index), Some(expected.as_str()));
    }
    assert_eq!(translated.get(untouched_index), Some("Icon URL"));
    assert_eq!(strings.get(0), Some("Hint"));
}

#[test]
fn null_and_empty_string_sentinels_remain_untouched_and_truncation_is_reported() {
    let mut strings = StringTable::new();
    let mut blocks = child(&mut strings, "field", 8);
    blocks[4] = word(65534);
    blocks[6] = word(65533);
    let mut records = word(1);
    records.extend(record(indexed(blocks)));
    let mut bytes = indexed(vec![vec![], vec![], records]);
    let translations = HashMap::from([
        ("field".into(), "text".into()),
        ("field-prompt".into(), "prompt".into()),
    ]);
    let translated = localized_strings(ByteBuffer::new(&bytes), &strings, &translations).unwrap();
    assert_eq!(translated.len(), strings.len());
    bytes.pop();
    assert!(localized_strings(ByteBuffer::new(&bytes), &strings, &translations).is_err());
}
