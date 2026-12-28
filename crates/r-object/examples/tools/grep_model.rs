// Searches every string-like property of a model for a substring:
//   cargo run -p r-object --example tools -- grep_model <file.rbxm> <needle> [context chars]
use rbx_dom_weak::types::Variant;

pub fn main() -> anyhow::Result<()> {
	let mut args = std::env::args().skip(1);
	let path = args.next().expect("file");
	let needle = args.next().expect("needle").to_lowercase();
	let context: usize = args.next().map(|value| value.parse().unwrap_or(80)).unwrap_or(80);
	let document = r_object::scene::load::read_file(std::path::Path::new(&path))?;
	let dom = &document.dom;
	let mut stack = vec![dom.root_ref()];
	let mut seen = std::collections::BTreeSet::new();
	while let Some(referent) = stack.pop() {
		let Some(instance) = dom.get_by_ref(referent) else { continue };
		stack.extend(instance.children().iter().copied());
		for (name, value) in &instance.properties {
			let text = match value {
				Variant::String(text) => text.clone(),
				Variant::ContentId(content) => content.as_str().to_string(),
				Variant::Content(content) => content.as_uri().unwrap_or_default().to_string(),
				Variant::BinaryString(bytes) => String::from_utf8_lossy(bytes.as_ref()).to_string(),
				_ => continue,
			};
			// lower case can be longer or shorter than the text: which of its characters each byte of it stands for
			let characters: Vec<char> = text.chars().collect();
			let (mut lower, mut of) = (String::new(), Vec::new());
			for (index, character) in characters.iter().enumerate() {
				lower.extend(character.to_lowercase());
				of.resize(lower.len(), index);
			}
			for (at, found) in lower.match_indices(&needle).filter(|(_, found)| !found.is_empty()) {
				let (first, last) = (of[at], of[at + found.len() - 1]);
				let shown = &characters[first.saturating_sub(context)..(last + 1 + context).min(characters.len())];
				let snippet: String = shown.iter().map(|&c| if c == '\n' { ' ' } else { c }).collect();
				if seen.insert(snippet.clone()) {
					println!("{}.{name}: {snippet}", document.path_of(referent));
				}
			}
		}
	}
	Ok(())
}
