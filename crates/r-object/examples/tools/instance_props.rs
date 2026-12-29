// Prints the properties of every instance of a class (and its children's classes / names):
//   cargo run -p r-object --example tools -- instance_props <file> <ClassName> [max instances]
pub fn main() -> anyhow::Result<()> {
	let mut args = std::env::args().skip(1);
	let path = args.next().expect("file");
	let class = args.next().expect("class");
	let limit: usize = args.next().map(|value| value.parse().unwrap_or(5)).unwrap_or(5);
	let document = r_object::scene::load::read_file(std::path::Path::new(&path))?;
	let dom = &document.dom;
	let mut stack = vec![dom.root_ref()];
	let mut shown = 0;
	let mut total = 0;
	while let Some(referent) = stack.pop() {
		let Some(instance) = dom.get_by_ref(referent) else { continue };
		stack.extend(instance.children().iter().copied());
		if instance.class != class {
			continue;
		}
		total += 1;
		if shown >= limit {
			continue;
		}
		shown += 1;
		// (its parent's path, as `--select` takes it)
		println!("{} {:?} in {}", instance.class, instance.name, document.path_of(instance.parent()));
		let mut properties: Vec<_> = instance.properties.iter().collect();
		properties.sort_by_key(|(name, _)| name.as_str());
		for (name, value) in properties {
			let text = format!("{value:?}");
			println!("  {name} = {}", crate::clipped(&text, 160));
		}
		for &child in instance.children() {
			if let Some(child) = dom.get_by_ref(child) {
				println!("  child {} {:?}", child.class, child.name);
			}
		}
	}
	println!("{total} instances of {class}");
	Ok(())
}
