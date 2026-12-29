//! The order of a view's see-through things: what lies at one depth keeps no order of its own once there are more than a few.
//!
//! A Roblox client on Windows orders them as Microsoft's `std::sort` does (github.com/microsoft/STL, `_Sort_unchecked`), which leaves
//! things that compare alike in the order they came in up to 32 of them, and mixes them by its own steps beyond. Client 0.751, 72 cards
//! in nine rows of eight, five of each row in one cell of the world and three in the next: 38 draws put in column by column, 19 row by
//! row, 18 with the three a little nearer and 2 all at one depth, each as this gives (notes/cost.md "The transparent queue").

use std::cmp::Ordering;

/// As many as are put in order one by one, which keeps things alike in the order they came in.
const FEW: usize = 32;
/// With more than this many the middle to part them by is guessed from nine of them, not three.
const NINE_FROM: usize = 41;

/// Puts `list` in `order` as Microsoft's `std::sort` does.
pub(super) fn sort<T>(list: &mut [T], order: &impl Fn(&T, &T) -> Ordering) {
	sort_within(list, order, list.len());
}

/// (the library sorts what is left another way once `depth` runs out, which no view comes near: here one by one)
fn sort_within<T>(list: &mut [T], order: &impl Fn(&T, &T) -> Ordering, depth: usize) {
	if list.len() <= FEW || depth == 0 {
		list.sort_by(order);
		return;
	}
	let (first, last) = part(list, order);
	let depth = depth / 2 + depth / 4;
	sort_within(&mut list[..first], order, depth);
	sort_within(&mut list[last..], order, depth);
}

/// Parts it round a guess of its middle: from where to where what compares alike with that one stands after.
fn part<T>(list: &mut [T], order: &impl Fn(&T, &T) -> Ordering) -> (usize, usize) {
	let end = list.len();
	guess_middle(list, order);
	let (mut first, mut last) = (end / 2, end / 2 + 1);
	while first > 0 && order(&list[first - 1], &list[first]).is_eq() {
		first -= 1;
	}
	while last < end && order(&list[last], &list[first]).is_eq() {
		last += 1;
	}
	let (mut up, mut down) = (last, first);
	loop {
		while up < end {
			match order(&list[up], &list[first]) {
				Ordering::Less => break,
				Ordering::Equal => {
					list.swap(last, up);
					last += 1;
				}
				Ordering::Greater => {}
			}
			up += 1;
		}
		while down > 0 {
			match order(&list[down - 1], &list[first]) {
				Ordering::Greater => break,
				Ordering::Equal => {
					first -= 1;
					list.swap(first, down - 1);
				}
				Ordering::Less => {}
			}
			down -= 1;
		}
		match (down == 0, up == end) {
			(true, true) => return (first, last),
			// no room below: the middle ones move up
			(true, false) => {
				if last != up {
					list.swap(first, last);
				}
				last += 1;
				list.swap(first, up);
				first += 1;
				up += 1;
			}
			// none above: they move down
			(false, true) => {
				down -= 1;
				first -= 1;
				list.swap(down, first);
				last -= 1;
				list.swap(first, last);
			}
			(false, false) => {
				down -= 1;
				list.swap(up, down);
				up += 1;
			}
		}
	}
}

/// Puts a guess of the middle one in the middle: of three, or of three such of three each.
fn guess_middle<T>(list: &mut [T], order: &impl Fn(&T, &T) -> Ordering) {
	let (middle, last) = (list.len() / 2, list.len() - 1);
	if list.len() > NINE_FROM {
		let step = list.len() / 8;
		middle_of(list, order, [0, step, 2 * step]);
		middle_of(list, order, [middle - step, middle, middle + step]);
		middle_of(list, order, [last - 2 * step, last - step, last]);
		middle_of(list, order, [step, middle, last - step]);
	} else {
		middle_of(list, order, [0, middle, last]);
	}
}

fn middle_of<T>(list: &mut [T], order: &impl Fn(&T, &T) -> Ordering, [first, middle, last]: [usize; 3]) {
	if order(&list[middle], &list[first]).is_lt() {
		list.swap(middle, first);
	}
	if order(&list[last], &list[middle]).is_lt() {
		list.swap(last, middle);
		if order(&list[middle], &list[first]).is_lt() {
			list.swap(middle, first);
		}
	}
}

#[cfg(test)]
mod tests {
	/// Client 0.751: how many draws 72 cards take by the order they came in, two looks wherever one depth holds both.
	#[test]
	fn things_of_one_depth_mix_as_a_client_mixes_them() {
		// (each card's depth, and whether it is one of the three on the right)
		let cards = |step: usize, nearer: usize, by_row: bool| -> Vec<(usize, bool)> {
			let mut cards: Vec<_> = (0..72)
				.map(|card| {
					let (column, row) = if by_row { (card % 8, card / 8) } else { (card / 9, card % 9) };
					(1_000 + row * step - if column >= 5 { nearer } else { 0 }, column >= 5)
				})
				.collect();
			// cell by cell
			cards.sort_by_key(|card| card.1);
			cards
		};
		let draws = |mut cards: Vec<(usize, bool)>| {
			super::sort(&mut cards, &|a, b| b.0.cmp(&a.0));
			assert!(cards.windows(2).all(|pair| pair[0].0 >= pair[1].0), "in order");
			1 + cards.windows(2).filter(|pair| pair[0].1 != pair[1].1).count()
		};
		assert_eq!([(0, 0, false), (20, 0, false), (20, 0, true), (20, 3, false)].map(|(step, nearer, by_row)| draws(cards(step, nearer, by_row))), [2, 38, 19, 18]);
	}

	#[test]
	fn a_list_of_any_length_comes_out_in_order() {
		let mut number = 1u32;
		for length in [0, 1, 2, 31, 32, 33, 41, 42, 500, 5_000] {
			for kinds in [1, 3, 50, 1_000_000] {
				let mut list: Vec<u32> = (0..length)
					.map(|_| {
						number = number.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
						(number >> 8) % kinds
					})
					.collect();
				let mut sorted = list.clone();
				sorted.sort();
				super::sort(&mut list, &|a, b| a.cmp(b));
				assert_eq!(list, sorted, "{length} of {kinds}");
			}
		}
	}
}
