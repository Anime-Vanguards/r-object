//! r-object in another program: that it compiles there at all, and copies a document without the vendored rbx_dom_weak.

#[cfg(test)]
mod tests {
	use r_object::scene::load::Document;
	use rbx_dom_weak::{InstanceBuilder, WeakDom};

	/// A copy is the same document, and no instance is shared, as the published crate can't: a [patch] here would hide what this is for.
	#[test]
	fn a_program_with_the_published_document_library_copies_a_document() {
		let part = |name: &str| InstanceBuilder::new("Part").with_name(name).with_property("Transparency", 0.25f32);
		let model = InstanceBuilder::new("Model").with_children([part("B"), part("A").with_child(part("C")), part("B")]);
		let document = Document::new(WeakDom::new(InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("Workspace").with_child(model))));
		let copy = document.copy();
		let listed = |dom: &WeakDom| -> Vec<_> {
			dom.descendants().map(|instance| (instance.referent(), instance.parent(), instance.children().to_vec(), instance.class, instance.name.clone(), instance.properties.clone())).collect()
		};
		assert_eq!(listed(&copy.dom), listed(&document.dom));
		assert_eq!(copy.roots, document.roots);
		assert!(document.dom.descendants().all(|instance| !std::ptr::eq(instance, copy.dom.get_by_ref(instance.referent()).unwrap())));
	}
}
