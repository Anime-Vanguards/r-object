//! An instance's properties, each value held once for all the instances that have it.

use std::borrow::Borrow;
use std::cell::RefCell;
use std::collections::hash_map;
use std::hash::Hash;
use std::iter::FromIterator;
use std::ops::Index;
use std::sync::{Arc, OnceLock};

use rbx_types::{CFrame, Color3, Matrix3, PhysicalProperties, UDim, Variant, Vector2, Vector3};
use ustr::{Ustr, UstrMap};

/// The properties of an [`Instance`][crate::Instance]: a map from names to values that reads, iterates and changes as a
/// `UstrMap<Variant>` does, in the same order. Its values are shared with other instances whose value is the same, bit for
/// bit, until one of them changes it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Properties {
    values: UstrMap<Arc<Variant>>,
}

/// An entry of [`Properties`], as the standard library's map has.
pub struct Entry<'a>(hash_map::Entry<'a, Ustr, Arc<Variant>>);

impl<'a> Entry<'a> {
    /// The value there, or `value` put in its place where there is none.
    pub fn or_insert(self, value: Variant) -> &'a mut Variant {
        Arc::make_mut(self.0.or_insert_with(|| Arc::new(value)))
    }

    /// The value there, or what `value` makes put in its place where there is none.
    pub fn or_insert_with<F: FnOnce() -> Variant>(self, value: F) -> &'a mut Variant {
        Arc::make_mut(self.0.or_insert_with(|| Arc::new(value())))
    }
}

fn owned(value: Arc<Variant>) -> Variant {
    Arc::try_unwrap(value).unwrap_or_else(|shared| Variant::clone(&shared))
}

impl Properties {
    /// The value of a property.
    #[inline]
    pub fn get<Q: ?Sized + Hash + Eq>(&self, name: &Q) -> Option<&Variant>
    where
        Ustr: Borrow<Q>,
    {
        self.values.get(name).map(|value| &**value)
    }

    /// The value of a property, to change: this instance's own from now on.
    pub fn get_mut<Q: ?Sized + Hash + Eq>(&mut self, name: &Q) -> Option<&mut Variant>
    where
        Ustr: Borrow<Q>,
    {
        self.values.get_mut(name).map(Arc::make_mut)
    }

    /// Whether the property has a value.
    #[inline]
    pub fn contains_key<Q: ?Sized + Hash + Eq>(&self, name: &Q) -> bool
    where
        Ustr: Borrow<Q>,
    {
        self.values.contains_key(name)
    }

    /// Sets a property, and gives the value it had.
    pub fn insert(&mut self, name: Ustr, value: Variant) -> Option<Variant> {
        self.values.insert(name, Arc::new(value)).map(owned)
    }

    /// Takes a property away, and gives the value it had.
    pub fn remove<Q: ?Sized + Hash + Eq>(&mut self, name: &Q) -> Option<Variant>
    where
        Ustr: Borrow<Q>,
    {
        self.values.remove(name).map(owned)
    }

    /// The place of a property, to fill where it has no value.
    pub fn entry(&mut self, name: Ustr) -> Entry<'_> {
        Entry(self.values.entry(name))
    }

    /// Keeps the properties `keep` says yes to.
    pub fn retain<F: FnMut(&Ustr, &Variant) -> bool>(&mut self, mut keep: F) {
        self.values.retain(|name, value| keep(name, value));
    }

    /// How many properties have a value.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Whether no property has a value.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Takes every property away.
    pub fn clear(&mut self) {
        self.values.clear();
    }

    /// Makes room for `additional` more.
    pub fn reserve(&mut self, additional: usize) {
        self.values.reserve(additional);
    }

    /// Gives back the room the properties don't need.
    pub fn shrink_to_fit(&mut self) {
        self.values.shrink_to_fit();
    }

    /// Every property and its value.
    pub fn iter(&self) -> Iter<'_> {
        Iter(self.values.iter())
    }

    /// Every property's name.
    pub fn keys(&self) -> impl Iterator<Item = &Ustr> {
        self.values.keys()
    }

    /// Every value.
    pub fn values(&self) -> impl Iterator<Item = &Variant> {
        self.values.values().map(|value| &**value)
    }

    /// Every value, to change. Each is this instance's own from now on, changed or not: where few change, find their names
    /// with [`iter`][Self::iter] and change those with [`get_mut`][Self::get_mut].
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut Variant> {
        self.values.values_mut().map(Arc::make_mut)
    }

    /// Changes the values `change` gives another for.
    pub(crate) fn rewrite<F: FnMut(&Variant) -> Option<Variant>>(&mut self, mut change: F) {
        for value in self.values.values_mut() {
            if let Some(changed) = change(value) {
                *value = Arc::new(changed);
            }
        }
    }

    pub(crate) fn of_shared<I: IntoIterator<Item = (Ustr, Arc<Variant>)>>(values: I) -> Self {
        Self {
            values: values.into_iter().collect(),
        }
    }

    pub(crate) fn to_shared(&self) -> Vec<(Ustr, Arc<Variant>)> {
        self.values
            .iter()
            .map(|(name, value)| (*name, Arc::clone(value)))
            .collect()
    }
}

impl Index<&Ustr> for Properties {
    type Output = Variant;

    fn index(&self, name: &Ustr) -> &Variant {
        &self.values[name]
    }
}

/// Every property of [`Properties`] and its value.
#[derive(Clone)]
pub struct Iter<'a>(hash_map::Iter<'a, Ustr, Arc<Variant>>);

impl<'a> Iterator for Iter<'a> {
    type Item = (&'a Ustr, &'a Variant);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(|(name, value)| (name, &**value))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl ExactSizeIterator for Iter<'_> {}

/// The properties and values that were in [`Properties`].
pub struct IntoIter(hash_map::IntoIter<Ustr, Arc<Variant>>);

impl Iterator for IntoIter {
    type Item = (Ustr, Variant);

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(|(name, value)| (name, owned(value)))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl ExactSizeIterator for IntoIter {}

impl<'a> IntoIterator for &'a Properties {
    type Item = (&'a Ustr, &'a Variant);
    type IntoIter = Iter<'a>;

    fn into_iter(self) -> Iter<'a> {
        self.iter()
    }
}

impl IntoIterator for Properties {
    type Item = (Ustr, Variant);
    type IntoIter = IntoIter;

    fn into_iter(self) -> IntoIter {
        IntoIter(self.values.into_iter())
    }
}

impl FromIterator<(Ustr, Variant)> for Properties {
    fn from_iter<I: IntoIterator<Item = (Ustr, Variant)>>(values: I) -> Self {
        Self::of_shared(
            values
                .into_iter()
                .map(|(name, value)| (name, shared(name, value))),
        )
    }
}

impl Extend<(Ustr, Variant)> for Properties {
    fn extend<I: IntoIterator<Item = (Ustr, Variant)>>(&mut self, values: I) {
        self.values.extend(
            values
                .into_iter()
                .map(|(name, value)| (name, shared(name, value))),
        );
    }
}

/// The values a thread met first and last of a property: most instances of a place have the one or the other.
struct Met {
    first: Arc<Variant>,
    last: Arc<Variant>,
}

/// `value`, or the same value met before under this name on this thread. `RBX_DOM_WEAK_SHARED_VALUES=off`: always `value`.
pub(crate) fn shared(name: Ustr, value: Variant) -> Arc<Variant> {
    static ON: OnceLock<bool> = OnceLock::new();
    thread_local! {
        static MET: RefCell<UstrMap<Met>> = RefCell::new(UstrMap::default());
    }
    let on =
        || std::env::var("RBX_DOM_WEAK_SHARED_VALUES").as_deref() != Ok("off");
    if !small(&value) || !*ON.get_or_init(on) {
        return Arc::new(value);
    }
    MET.with(|met| match met.borrow_mut().entry(name) {
        hash_map::Entry::Occupied(mut met) => {
            let met = met.get_mut();
            if same(&met.last, &value) {
                Arc::clone(&met.last)
            } else if same(&met.first, &value) {
                Arc::clone(&met.first)
            } else {
                met.last = Arc::new(value);
                Arc::clone(&met.last)
            }
        }
        hash_map::Entry::Vacant(place) => {
            let value = Arc::new(value);
            place.insert(Met {
                first: Arc::clone(&value),
                last: Arc::clone(&value),
            });
            value
        }
    })
}

/// Whether a value is one [`same`] can tell, with little on the heap: what a thread keeps after its document is gone.
fn small(value: &Variant) -> bool {
    const MOST: usize = 256;
    match value {
        Variant::String(text) => text.len() <= MOST,
        Variant::BinaryString(bytes) => AsRef::<[u8]>::as_ref(bytes).len() <= MOST,
        Variant::ContentId(id) => id.as_str().len() <= MOST,
        Variant::Tags(tags) => tags.is_empty(),
        Variant::Attributes(attributes) => attributes.is_empty(),
        Variant::NumberSequence(sequence) => sequence.keypoints.len() <= 20,
        Variant::ColorSequence(sequence) => sequence.keypoints.len() <= 20,
        Variant::PhysicalProperties(PhysicalProperties::Default) => true,
        Variant::Axes(_)
        | Variant::Bool(_)
        | Variant::BrickColor(_)
        | Variant::CFrame(_)
        | Variant::Color3(_)
        | Variant::Color3uint8(_)
        | Variant::Content(_)
        | Variant::Enum(_)
        | Variant::Faces(_)
        | Variant::Float32(_)
        | Variant::Float64(_)
        | Variant::Font(_)
        | Variant::Int32(_)
        | Variant::Int64(_)
        | Variant::NumberRange(_)
        | Variant::OptionalCFrame(_)
        | Variant::Rect(_)
        | Variant::Ref(_)
        | Variant::SecurityCapabilities(_)
        | Variant::UDim(_)
        | Variant::UDim2(_)
        | Variant::Vector2(_)
        | Variant::Vector3(_) => true,
        _ => false,
    }
}

/// Whether two values are the same bit for bit: 0 and -0 are not, a NaN and itself are.
fn same(a: &Variant, b: &Variant) -> bool {
    let float = |a: f32, b: f32| a.to_bits() == b.to_bits();
    let two = |a: Vector2, b: Vector2| float(a.x, b.x) && float(a.y, b.y);
    let three = |a: Vector3, b: Vector3| float(a.x, b.x) && float(a.y, b.y) && float(a.z, b.z);
    let turn = |a: Matrix3, b: Matrix3| three(a.x, b.x) && three(a.y, b.y) && three(a.z, b.z);
    let frame =
        |a: CFrame, b: CFrame| three(a.position, b.position) && turn(a.orientation, b.orientation);
    let color = |a: Color3, b: Color3| float(a.r, b.r) && float(a.g, b.g) && float(a.b, b.b);
    let length = |a: UDim, b: UDim| float(a.scale, b.scale) && a.offset == b.offset;
    match (a, b) {
        (Variant::Float32(a), Variant::Float32(b)) => float(*a, *b),
        (Variant::Float64(a), Variant::Float64(b)) => a.to_bits() == b.to_bits(),
        (Variant::Vector2(a), Variant::Vector2(b)) => two(*a, *b),
        (Variant::Vector3(a), Variant::Vector3(b)) => three(*a, *b),
        (Variant::CFrame(a), Variant::CFrame(b)) => frame(*a, *b),
        (Variant::OptionalCFrame(a), Variant::OptionalCFrame(b)) => match (a, b) {
            (Some(a), Some(b)) => frame(*a, *b),
            (None, None) => true,
            _ => false,
        },
        (Variant::Color3(a), Variant::Color3(b)) => color(*a, *b),
        (Variant::UDim(a), Variant::UDim(b)) => length(*a, *b),
        (Variant::UDim2(a), Variant::UDim2(b)) => length(a.x, b.x) && length(a.y, b.y),
        (Variant::NumberRange(a), Variant::NumberRange(b)) => {
            float(a.min, b.min) && float(a.max, b.max)
        }
        (Variant::Rect(a), Variant::Rect(b)) => two(a.min, b.min) && two(a.max, b.max),
        (Variant::NumberSequence(a), Variant::NumberSequence(b)) => {
            a.keypoints.len() == b.keypoints.len()
                && a.keypoints.iter().zip(&b.keypoints).all(|(a, b)| {
                    float(a.time, b.time)
                        && float(a.value, b.value)
                        && float(a.envelope, b.envelope)
                })
        }
        (Variant::ColorSequence(a), Variant::ColorSequence(b)) => {
            a.keypoints.len() == b.keypoints.len()
                && a.keypoints
                    .iter()
                    .zip(&b.keypoints)
                    .all(|(a, b)| float(a.time, b.time) && color(a.color, b.color))
        }
        (
            Variant::PhysicalProperties(PhysicalProperties::Default),
            Variant::PhysicalProperties(PhysicalProperties::Default),
        ) => true,
        (Variant::Tags(a), Variant::Tags(b)) => a.is_empty() && b.is_empty(),
        (Variant::Attributes(a), Variant::Attributes(b)) => a.is_empty() && b.is_empty(),
        // (no float in these)
        (Variant::Axes(_), Variant::Axes(_))
        | (Variant::BinaryString(_), Variant::BinaryString(_))
        | (Variant::Bool(_), Variant::Bool(_))
        | (Variant::BrickColor(_), Variant::BrickColor(_))
        | (Variant::Color3uint8(_), Variant::Color3uint8(_))
        | (Variant::Content(_), Variant::Content(_))
        | (Variant::ContentId(_), Variant::ContentId(_))
        | (Variant::Enum(_), Variant::Enum(_))
        | (Variant::Faces(_), Variant::Faces(_))
        | (Variant::Font(_), Variant::Font(_))
        | (Variant::Int32(_), Variant::Int32(_))
        | (Variant::Int64(_), Variant::Int64(_))
        | (Variant::Ref(_), Variant::Ref(_))
        | (Variant::SecurityCapabilities(_), Variant::SecurityCapabilities(_))
        | (Variant::String(_), Variant::String(_)) => a == b,
        _ => false,
    }
}
