//! Options and presets of the single Shape tool that 0.2 had, for the six
//! shape tools there are now.

use serde_json::{Map, Value, json};

use super::Tool;

/// Today's tool for what the old Shape tool was set to.
fn tool_of(choice: &str) -> Tool {
    match choice {
        "Ellipse" => Tool::Ellipse,
        "Line" => Tool::Line,
        "Polygon" | "Star" => Tool::Polygon,
        "Triangle" => Tool::Triangle,
        "Custom" => Tool::CustomShape,
        _ => Tool::Rectangle,
    }
}

/// Puts old shape options in today's terms: a star is a polygon with a star
/// ratio, and a plain polygon has a ratio of 100 percent.
pub fn shape_options(values: &mut Map<String, Value>) {
    let Some(Value::Object(shape)) = values.get_mut("shape") else {
        return;
    };
    let Some(choice) = shape.remove("choice") else {
        return;
    };
    if choice == "Star" {
        if let Some(points) = shape.remove("star_points") {
            shape.insert("sides".into(), points);
        }
    } else {
        shape.insert("star_ratio".into(), json!(1.0));
    }
}

/// Shares out presets saved for "Shape" among the tools they were made for.
pub fn split_presets(presets: &mut Map<String, Value>) {
    let Some(Value::Array(old)) = presets.remove("Shape") else {
        return;
    };
    for preset in old {
        let choice = preset
            .pointer("/values/shape/choice")
            .and_then(Value::as_str)
            .unwrap_or("Rectangle");
        let list = presets
            .entry(tool_of(choice).label())
            .or_insert_with(|| json!([]));
        if let Value::Array(list) = list {
            list.push(preset);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_star_becomes_a_polygon_preset() {
        let mut all = json!({"Shape": [
            {"name": "Five", "values": {"shape": {"choice": "Star", "star_points": 7, "star_ratio": 0.4}}},
            {"name": "Box", "values": {"shape": {"choice": "Rectangle", "radius": 9.0}}},
        ], "Brush": []});
        split_presets(all.as_object_mut().unwrap());
        assert!(all.get("Shape").is_none());
        assert_eq!(all["Rectangle"][0]["name"], "Box");
        let mut values = all["Polygon"][0]["values"].as_object().unwrap().clone();
        shape_options(&mut values);
        assert_eq!(values["shape"]["sides"], 7);
        assert_eq!(values["shape"]["star_ratio"], 0.4);
        let mut polygon = json!({"shape": {"choice": "Polygon", "star_ratio": 0.5}});
        shape_options(polygon.as_object_mut().unwrap());
        assert_eq!(polygon["shape"]["star_ratio"], 1.0);
    }
}
