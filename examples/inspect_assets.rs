//! Phase-1 asset inspector for the character GLBs.
//!
//! Run: `cargo run --example inspect_assets -- [dir]` (default `assets/characters`).
//!
//! It reads each `.glb` container directly and prints the glTF structure
//! (nodes, meshes, materials, morph targets, skins, attributes, textures).
//! It uses `serde_json`, which is already a dependency, rather than adding the
//! `gltf` crate: this reaches fields Bevy's `Gltf` asset hides (morph-target
//! names, `extensionsUsed`) and does not touch the build graph.
//!
//! Read-only: it never writes or modifies any asset.

use serde_json::Value;
use std::path::{Path, PathBuf};

fn main() {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "assets/characters".to_string());
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|err| panic!("cannot read {dir}: {err}"))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("glb") | Some("gltf")
            )
        })
        .collect();
    files.sort();

    if files.is_empty() {
        println!("no .glb/.gltf files found in {dir}");
        return;
    }

    for path in &files {
        inspect(path);
    }
}

fn inspect(path: &Path) {
    println!("\n==================================================================");
    println!("FILE: {}", path.display());
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) => {
            println!("  could not read: {err}");
            return;
        }
    };
    if bytes.len() < 12 || &bytes[0..4] != b"glTF" {
        println!("  not a binary glTF (.glb); skipping");
        return;
    }

    let (json, bin) = match parse_glb(&bytes) {
        Ok(pair) => pair,
        Err(err) => {
            println!("  parse error: {err}");
            return;
        }
    };

    println!(
        "  asset.generator = {}   version = {}",
        str_at(&json, &["asset", "generator"]).unwrap_or("(none)"),
        str_at(&json, &["asset", "version"]).unwrap_or("?")
    );
    println!(
        "  extensionsUsed  = {:?}",
        json.get("extensionsUsed")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>())
            .unwrap_or_default()
    );

    materials(&json);
    textures(&json, &bin);
    skins(&json);
    meshes(&json);
    animations(&json);
    hierarchy(&json);
    arm_pose(&json);
    eyes(&json);
}

// ---- sections ---------------------------------------------------------------

fn materials(json: &Value) {
    let mats = array_at(json, &["materials"]);
    println!("\n  -- Materials ({}) --", mats.len());
    for (index, m) in mats.iter().enumerate() {
        let pbr = m.get("pbrMetallicRoughness").cloned().unwrap_or(Value::Null);
        let base = pbr
            .get("baseColorFactor")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_f64)
                    .map(|v| format!("{v:.3}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_else(|| "default 1,1,1,1".to_string());
        let tex = pbr
            .get("baseColorTexture")
            .and_then(|t| t.get("index"))
            .and_then(Value::as_u64)
            .map(|i| format!("tex#{i}"))
            .unwrap_or_else(|| "none".to_string());
        let extensions = m
            .get("extensions")
            .and_then(Value::as_object)
            .map(|o| o.keys().cloned().collect::<Vec<_>>())
            .unwrap_or_default();
        println!(
            "    mat#{index} '{}': baseColorFactor=[{base}] baseColorTexture={tex} alphaMode={} doubleSided={} metallic={} roughness={} extensions={:?}",
            m.get("name").and_then(Value::as_str).unwrap_or("(unnamed)"),
            m.get("alphaMode").and_then(Value::as_str).unwrap_or("OPAQUE"),
            m.get("doubleSided").and_then(Value::as_bool).unwrap_or(false),
            pbr.get("metallicFactor").and_then(Value::as_f64).unwrap_or(1.0),
            pbr.get("roughnessFactor").and_then(Value::as_f64).unwrap_or(1.0),
            extensions
        );
    }
}

fn textures(json: &Value, bin: &[u8]) {
    let images = array_at(json, &["images"]);
    println!("\n  -- Images ({}) --", images.len());
    for (index, image) in images.iter().enumerate() {
        let name = image.get("name").and_then(Value::as_str).unwrap_or("(unnamed)");
        let mime = image.get("mimeType").and_then(Value::as_str).unwrap_or("?");
        let size = image
            .get("bufferView")
            .and_then(Value::as_u64)
            .and_then(|view| image_size(json, bin, view as usize));
        println!("    image#{index} '{name}': mime={mime} resolution={size:?}");
    }
    let textures = array_at(json, &["textures"]);
    println!("  -- Textures ({}) --", textures.len());
    for (index, texture) in textures.iter().enumerate() {
        println!(
            "    tex#{index} '{}': image#{}",
            texture.get("name").and_then(Value::as_str).unwrap_or("(unnamed)"),
            texture.get("source").and_then(Value::as_u64).unwrap_or(0)
        );
    }
}

fn animations(json: &Value) {
    let anims = array_at(json, &["animations"]);
    println!("\n  -- Animations ({}) --", anims.len());
    for (index, anim) in anims.iter().enumerate() {
        let channels = anim
            .get("channels")
            .and_then(Value::as_array)
            .map(Vec::len)
            .unwrap_or(0);
        let samplers = anim
            .get("samplers")
            .and_then(Value::as_array)
            .map(Vec::len)
            .unwrap_or(0);
        println!(
            "    anim#{index} '{}': channels={channels} samplers={samplers}",
            anim.get("name").and_then(Value::as_str).unwrap_or("(unnamed)")
        );
    }
}

fn skins(json: &Value) {
    let skins = array_at(json, &["skins"]);
    println!("\n  -- Skins ({}) --", skins.len());
    let mut joint_lists: Vec<Vec<String>> = Vec::new();
    for (index, skin) in skins.iter().enumerate() {
        let joints = skin.get("joints").and_then(Value::as_array).cloned().unwrap_or_default();
        let names: Vec<String> = joints
            .iter()
            .filter_map(Value::as_u64)
            .map(|node| node_name(json, node as usize))
            .collect();
        println!(
            "    skin#{index} '{}': {} joints: {}",
            skin.get("name").and_then(Value::as_str).unwrap_or("(unnamed)"),
            names.len(),
            names.join(", ")
        );
        joint_lists.push(names);
    }
    if joint_lists.len() > 1 {
        let first = &joint_lists[0];
        for (index, list) in joint_lists.iter().enumerate().skip(1) {
            println!("    skin#{index} joint names+order == skin#0: {}", list == first);
        }
    }
}

fn meshes(json: &Value) {
    let meshes = array_at(json, &["meshes"]);
    println!("\n  -- Meshes ({}) --", meshes.len());
    let mut total_vertices = 0u64;
    let mut total_triangles = 0u64;
    for (index, mesh) in meshes.iter().enumerate() {
        let morph_names = mesh
            .get("extras")
            .and_then(|e| e.get("targetNames"))
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>())
            .unwrap_or_default();
        let prims = mesh.get("primitives").and_then(Value::as_array).cloned().unwrap_or_default();
        println!(
            "    mesh#{index} '{}': primitives={} morph_targets={} names={:?}",
            mesh.get("name").and_then(Value::as_str).unwrap_or("(unnamed)"),
            prims.len(),
            prims.first().and_then(|p| p.get("targets")).and_then(Value::as_array).map(Vec::len).unwrap_or(0),
            morph_names
        );
        for (prim_index, prim) in prims.iter().enumerate() {
            let attrs = prim.get("attributes").and_then(Value::as_object);
            let attr_keys: Vec<&str> = attrs.map(|o| o.keys().map(String::as_str).collect()).unwrap_or_default();
            let vertices = attrs
                .and_then(|o| o.get("POSITION"))
                .and_then(Value::as_u64)
                .and_then(|acc| accessor_count(json, acc as usize))
                .unwrap_or(0);
            let indices = prim
                .get("indices")
                .and_then(Value::as_u64)
                .and_then(|acc| accessor_count(json, acc as usize))
                .unwrap_or(0);
            let triangles = if indices > 0 { indices / 3 } else { vertices / 3 };
            total_vertices += vertices;
            total_triangles += triangles;
            let material = prim
                .get("material")
                .and_then(Value::as_u64)
                .map(|m| format!("mat#{m} '{}'", str_at(json, &["materials", &m.to_string(), "name"]).unwrap_or("?")))
                .unwrap_or_else(|| "(default material)".to_string());
            println!(
                "        prim#{prim_index}: vertices={vertices} triangles={triangles} material={material} attributes={attr_keys:?}"
            );
        }
    }
    println!("    TOTAL: vertices={total_vertices} triangles={total_triangles}");
}

fn hierarchy(json: &Value) {
    println!("\n  -- Scenes / node hierarchy --");
    let scenes = array_at(json, &["scenes"]);
    for (index, scene) in scenes.iter().enumerate() {
        println!(
            "    scene#{index} '{}'",
            scene.get("name").and_then(Value::as_str).unwrap_or("(unnamed)")
        );
        if let Some(roots) = scene.get("nodes").and_then(Value::as_array) {
            for root in roots.iter().filter_map(Value::as_u64) {
                print_node(json, root as usize, 3);
            }
        }
    }
    for (index, node) in array_at(json, &["nodes"]).iter().enumerate() {
        if let Some(skin) = node.get("skin").and_then(Value::as_u64) {
            println!(
                "    node#{index} '{}' uses skin#{skin}",
                node.get("name").and_then(Value::as_str).unwrap_or("(unnamed)")
            );
        }
    }
}

fn print_node(json: &Value, index: usize, depth: usize) {
    let node = &json["nodes"][index];
    let pad = "  ".repeat(depth);
    let mesh = node
        .get("mesh")
        .and_then(Value::as_u64)
        .map(|m| format!("mesh#{m} '{}'", str_at(json, &["meshes", &m.to_string(), "name"]).unwrap_or("?")))
        .unwrap_or_else(|| "-".to_string());
    println!(
        "{pad}node#{index} '{}' mesh={}",
        node.get("name").and_then(Value::as_str).unwrap_or("(unnamed)"),
        mesh
    );
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children.iter().filter_map(Value::as_u64) {
            print_node(json, child as usize, depth + 1);
        }
    }
}

fn eyes(json: &Value) {
    println!("\n  -- Eye-related names --");
    let mut hits: Vec<String> = Vec::new();
    for (label, key) in [("node", "nodes"), ("mesh", "meshes"), ("material", "materials")] {
        for (index, item) in array_at(json, &[key]).iter().enumerate() {
            if let Some(name) = item.get("name").and_then(Value::as_str) {
                let lower = name.to_ascii_lowercase();
                if ["eye", "iris", "pupil", "sclera", "cornea", "lash", "brow"]
                    .iter()
                    .any(|kw| lower.contains(kw))
                {
                    hits.push(format!("{label}#{index} '{name}'"));
                }
            }
        }
    }
    if hits.is_empty() {
        println!("    none (no node/mesh/material name contains eye/iris/pupil/sclera/cornea)");
    } else {
        for hit in hits {
            println!("    {hit}");
        }
    }
}

// ---- helpers ----------------------------------------------------------------

fn parse_glb(bytes: &[u8]) -> Result<(Value, Vec<u8>), String> {
    let mut offset = 12usize;
    let mut json = None;
    let mut bin = Vec::new();
    while offset + 8 <= bytes.len() {
        let len = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
        let ctype = &bytes[offset + 4..offset + 8];
        let start = offset + 8;
        let end = (start + len).min(bytes.len());
        let data = &bytes[start..end];
        match ctype {
            b"JSON" => json = Some(serde_json::from_slice(data).map_err(|e| e.to_string())?),
            b"BIN\0" => bin = data.to_vec(),
            _ => {}
        }
        offset = start + len;
    }
    json.map(|j| (j, bin)).ok_or_else(|| "no JSON chunk".to_string())
}

fn array_at<'a>(json: &'a Value, path: &[&str]) -> &'a [Value] {
    let mut current = json;
    for key in path {
        current = match current.get(key) {
            Some(value) => value,
            None => return &[],
        };
    }
    current.as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn str_at<'a>(json: &'a Value, path: &[&str]) -> Option<&'a str> {
    let mut current = json;
    for key in path {
        current = match current {
            Value::Array(items) => items.get(key.parse::<usize>().ok()?)?,
            other => other.get(*key)?,
        };
    }
    current.as_str()
}

fn node_name(json: &Value, index: usize) -> String {
    str_at(json, &["nodes", &index.to_string(), "name"])
        .unwrap_or("?")
        .to_string()
}

fn accessor_count(json: &Value, index: usize) -> Option<u64> {
    json.get("accessors")?.get(index)?.get("count")?.as_u64()
}

fn image_size(json: &Value, bin: &[u8], view_index: usize) -> Option<(u32, u32)> {
    let view = json.get("bufferViews")?.get(view_index)?;
    let offset = view.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
    let length = view.get("byteLength").and_then(Value::as_u64)? as usize;
    let data = bin.get(offset..offset + length)?;
    png_size(data).or_else(|| jpeg_size(data))
}

fn png_size(data: &[u8]) -> Option<(u32, u32)> {
    if data.len() >= 24 && &data[0..8] == b"\x89PNG\r\n\x1a\n" && &data[12..16] == b"IHDR" {
        let w = u32::from_be_bytes(data[16..20].try_into().unwrap());
        let h = u32::from_be_bytes(data[20..24].try_into().unwrap());
        Some((w, h))
    } else {
        None
    }
}

fn jpeg_size(data: &[u8]) -> Option<(u32, u32)> {
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return None;
    }
    let mut i = 2;
    while i + 9 < data.len() {
        if data[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = data[i + 1];
        if marker == 0xD8 || marker == 0xD9 {
            i += 2;
            continue;
        }
        let len = ((data[i + 2] as usize) << 8) | data[i + 3] as usize;
        if (0xC0..=0xCF).contains(&marker) && marker != 0xC4 && marker != 0xC8 && marker != 0xCC {
            let h = ((data[i + 5] as u32) << 8) | data[i + 6] as u32;
            let w = ((data[i + 7] as u32) << 8) | data[i + 8] as u32;
            return Some((w, h));
        }
        i += 2 + len;
    }
    None
}

// ---- arm pose (rest) --------------------------------------------------------

fn qmul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

fn qrot(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let qv = [v[0], v[1], v[2], 0.0];
    let inv = [-q[0], -q[1], -q[2], q[3]];
    let r = qmul(qmul(q, qv), inv);
    [r[0], r[1], r[2]]
}

fn v3(json: &Value, key: &str, default: [f32; 3]) -> [f32; 3] {
    json.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            let f = |i: usize| a.get(i).and_then(Value::as_f64).unwrap_or(0.0) as f32;
            [f(0), f(1), f(2)]
        })
        .unwrap_or(default)
}

fn q4(json: &Value) -> [f32; 4] {
    json.get("rotation")
        .and_then(Value::as_array)
        .map(|a| {
            let f = |i: usize| a.get(i).and_then(Value::as_f64).unwrap_or(0.0) as f32;
            [f(0), f(1), f(2), f(3)]
        })
        .unwrap_or([0.0, 0.0, 0.0, 1.0])
}

/// Reports the rest-pose arm angle (angle of the upper arm from straight-down).
/// 90° = T-pose, ~45° = A-pose. Helps confirm the rest pose before retargeting.
fn arm_pose(json: &Value) {
    let nodes = array_at(json, &["nodes"]);
    let n = nodes.len();
    let mut parent = vec![usize::MAX; n];
    for (i, node) in nodes.iter().enumerate() {
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            for child in children.iter().filter_map(Value::as_u64) {
                parent[child as usize] = i;
            }
        }
    }

    let mut world_t = vec![[0.0f32; 3]; n];
    let mut world_q = vec![[0.0f32, 0.0, 0.0, 1.0]; n];
    for i in 0..n {
        let lt = v3(&nodes[i], "translation", [0.0, 0.0, 0.0]);
        let lq = q4(&nodes[i]);
        if parent[i] != usize::MAX {
            let p = parent[i];
            let r = qrot(world_q[p], lt);
            world_t[i] = [world_t[p][0] + r[0], world_t[p][1] + r[1], world_t[p][2] + r[2]];
            world_q[i] = qmul(world_q[p], lq);
        } else {
            world_t[i] = lt;
            world_q[i] = lq;
        }
    }

    // Map by node name (also tolerating exporter suffixes like `_1`).
    let find = |target: &str| -> Option<[f32; 3]> {
        nodes
            .iter()
            .enumerate()
            .find(|(_, node)| {
                node.get("name")
                    .and_then(Value::as_str)
                    .map(|name| name.to_ascii_lowercase().contains(target))
                    .unwrap_or(false)
            })
            .map(|(i, _)| world_t[i])
    };

    println!("\n  -- Arm rest pose --");
    for side in ["l", "r"] {
        let clavicle = find(&format!("clavicle_{side}"));
        let hand = find(&format!("hand_{side}"));
        match (clavicle, hand) {
            (Some(c), Some(h)) => {
                let dir = [h[0] - c[0], h[1] - c[1], h[2] - c[2]];
                let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
                if len > 1e-4 {
                    let dy = (dir[1] / len).clamp(-1.0, 1.0);
                    let angle = dy.acos().to_degrees();
                    println!(
                        "    {side} arm: {:.1} deg from straight-down (90=T-pose, ~45=A-pose)",
                        angle
                    );
                } else {
                    println!("    {side} arm: zero length (unusual)");
                }
            }
            _ => println!("    {side} arm: clavicle/hand bones not found (unrigged?)"),
        }
    }
}
