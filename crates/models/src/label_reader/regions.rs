//! Turns the map of the detector, which says how likely each pixel is text, into rectangles.

use std::f32::consts::{FRAC_PI_2, PI};

// From the settings of the model.
const MIN_PIXEL: f32 = 0.2;
const MIN_REGION: f32 = 0.4;
/// The map only marks the inner part of the text.
const GROWTH: f32 = 1.4;
const MIN_SIDE: f32 = 3.0;

#[derive(Clone, Copy, Debug)]
pub struct Region {
    pub center: (f32, f32),
    /// Along the text, unless it is a single character.
    pub width: f32,
    pub height: f32,
    /// Clockwise, from -90 to 90 degrees, so the text may be upside down.
    pub angle: f32,
}

/// The scale is from the map to the photo.
pub fn regions(map: &[f32], width: usize, scale: (f32, f32)) -> Vec<Region> {
    let mut is_seen = vec![false; map.len()];
    let mut regions = Vec::new();
    for start in 0..map.len() {
        if is_seen[start] || map[start] <= MIN_PIXEL {
            continue;
        }
        let pixels = connected(map, width, start, &mut is_seen);
        let likely = pixels.iter().map(|pixel| map[*pixel]).sum::<f32>() / pixels.len() as f32;
        if likely < MIN_REGION {
            continue;
        }
        let mut points = Vec::from_iter(
            pixels.iter().map(|pixel| ((pixel % width) as f32 + 0.5, (pixel / width) as f32 + 0.5)),
        );
        let region = grow(smallest_rectangle(&hull(&mut points)));
        if region.height >= MIN_SIDE {
            let center = (region.center.0 * scale.0, region.center.1 * scale.1);
            // Both scales are almost the same.
            let (width, height) = (region.width * scale.0, region.height * scale.1);
            regions.push(Region { center, width, height, ..region });
        }
    }
    regions
}

fn connected(map: &[f32], width: usize, start: usize, is_seen: &mut [bool]) -> Vec<usize> {
    let mut found = vec![start];
    is_seen[start] = true;
    let mut next = 0;
    while let Some(&pixel) = found.get(next) {
        next += 1;
        let (x, y) = (pixel % width, pixel / width);
        for y in y.saturating_sub(1)..=(y + 1).min(map.len() / width - 1) {
            for x in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                let neighbour = y * width + x;
                if !is_seen[neighbour] && map[neighbour] > MIN_PIXEL {
                    is_seen[neighbour] = true;
                    found.push(neighbour);
                }
            }
        }
    }
    found
}

type Point = (f32, f32);

/// The corners of the convex hull, with Andrew's monotone chain.
fn hull(points: &mut [Point]) -> Vec<Point> {
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut hull = half_hull(points.iter());
    hull.extend(half_hull(points.iter().rev()));
    hull
}

fn half_hull<'a>(points: impl Iterator<Item = &'a Point>) -> Vec<Point> {
    let mut half: Vec<Point> = Vec::new();
    for &point in points {
        while let [.., a, b] = half[..]
            && (b.0 - a.0) * (point.1 - a.1) <= (b.1 - a.1) * (point.0 - a.0)
        {
            half.pop();
        }
        half.push(point);
    }
    // The other half starts with it.
    half.pop();
    half
}

/// One of its sides is always on a side of the hull.
fn smallest_rectangle(hull: &[Point]) -> Region {
    let sides = hull.iter().zip(hull.iter().cycle().skip(1));
    let angles = sides.map(|(a, b)| (b.1 - a.1).atan2(b.0 - a.0));
    let rectangles = angles.chain([0.0]).map(|angle| rectangle(hull, angle));
    let area = |region: &Region| region.width * region.height;
    let smallest = rectangles.min_by(|a, b| area(a).total_cmp(&area(b)));
    let mut region = smallest.expect("there is at least the angle 0");
    if region.width < region.height {
        (region.width, region.height) = (region.height, region.width);
        region.angle += FRAC_PI_2;
    }
    region.angle = (region.angle + FRAC_PI_2).rem_euclid(PI) - FRAC_PI_2;
    region
}

/// Around all points, turned by the angle.
fn rectangle(points: &[Point], angle: f32) -> Region {
    let (sin, cos) = angle.sin_cos();
    let (mut min, mut max) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    for (x, y) in points {
        let (right, down) = (x * cos + y * sin, y * cos - x * sin);
        min = (min.0.min(right), min.1.min(down));
        max = (max.0.max(right), max.1.max(down));
    }
    let (right, down) = ((min.0 + max.0) / 2.0, (min.1 + max.1) / 2.0);
    let center = (right * cos - down * sin, right * sin + down * cos);
    // The points are in the middle of their pixels.
    Region { center, width: max.0 - min.0 + 1.0, height: max.1 - min.1 + 1.0, angle }
}

fn grow(region: Region) -> Region {
    let Region { width, height, .. } = region;
    let added = GROWTH * width * height / (width + height);
    Region { width: width + added, height: height + added, ..region }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_turned_text() {
        const SIDE: usize = 200;
        let angle = 30_f32.to_radians();
        let (sin, cos) = angle.sin_cos();
        let map = Vec::from_iter((0..SIDE * SIDE).map(|pixel| {
            let (x, y) = ((pixel % SIDE) as f32 - 100.0, (pixel / SIDE) as f32 - 80.0);
            let is_text = (x * cos + y * sin).abs() < 60.0 && (y * cos - x * sin).abs() < 5.0;
            if is_text { 0.9 } else { 0.0 }
        }));
        let [region] = regions(&map, SIDE, (2.0, 2.0))[..] else { panic!() };
        assert!((region.center.0 - 200.0).abs() < 2.0 && (region.center.1 - 160.0).abs() < 2.0);
        assert!((region.angle - angle).abs() < 0.02, "{region:?}");
        assert!((region.width / 2.0 - 133.0).abs() < 4.0, "{region:?}");
        assert!((region.height / 2.0 - 23.0).abs() < 4.0, "{region:?}");
    }
}
