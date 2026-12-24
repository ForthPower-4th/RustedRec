//! Unified geometry interface for the renderer.
//!
//! Everything here is a plain helper or type; modules that need geometry import
//! from `crate::geometry` instead of defining their own local copies.
mod angle{
    use std::f32::consts::{FRAC_PI_2, PI};
    use super::vector::Vec2;
    /// C# `giveDirFor90degrToLine`.
    pub fn give_dir_for_90_degr_to_line(pnt1: Vec2, pnt2: Vec2) -> Vec2 {
        let ydiff = pnt1.y - pnt2.y;
        let xdiff = pnt1.x - pnt2.x;
        let dir = if xdiff != 0.0 { ydiff / xdiff } else { 1.0 };
        let new_dir = if dir != 0.0 { -1.0 / dir } else { 1.0 };
        let mut new_pnt = Vec2::new(1.0, new_dir);
        let fac = if pnt2.y < pnt1.y { 1.0 } else { -1.0 };
        new_pnt = new_pnt * fac;
        new_pnt / new_pnt.length()
    }

    /// C# `giveDirFor90degrToLineLB`.
    pub fn give_dir_for_90_degr_to_line_lb(pnt1: Vec2, pnt2: Vec2) -> Vec2 {
        let ydiff = pnt1.y - pnt2.y;
        let xdiff = pnt1.x - pnt2.x;
        if ydiff == 0.0 {
            return Vec2::new(0.0, 1.0);
        }
        if xdiff == 0.0 {
            return Vec2::new(1.0, 0.0);
        }
        let new_pnt = Vec2::new(1.0, -1.0 / (ydiff / xdiff));
        new_pnt / new_pnt.length()
    }

    /// C# `degToVecFac2`: like `degToVec`, with independent horizontal/vertical scale.
    pub fn deg_to_vec_fac2(deg: f32, fac_h: f32, fac_v: f32) -> Vec2 {
        let deg = -(deg + 90.0);
        let rad = (deg / 360.0) * PI * 2.0;
        Vec2::new(-rad.cos() * fac_h, rad.sin() * fac_v)
    }

    /// C# `lookAtPoint`, returning an angle in degrees.
    pub fn look_at_point(pos: Vec2, look_at: Vec2) -> f32 {
        let y_diff = look_at.y - pos.y;
        let x_diff = pos.x - look_at.x;
        let rotation = if x_diff != 0.0 {
            (y_diff / x_diff).atan()
        } else {
            1.5 * PI
        };
        let fix = if look_at.x > pos.x { 0.0 } else { PI };
        (fix - rotation) * 180.0 / PI + 90.0
    }

    /// C# `vecToRadLB`.
    pub fn vec_to_rad(vec: Vec2) -> f32 {
        if vec.x == 0.0 {
            if vec.y < 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 }
        } else if vec.x < 0.0 {
            (vec.y / vec.x).atan() - PI
        } else {
            (vec.y / vec.x).atan()
        }
    }
}
mod camera{
    use super::rect::LRect;
    use super::vector::Vec2;
    pub const FINAL_WIDTH: usize = 1400;
    pub const FINAL_HEIGHT: usize = 800;

    /// C# `depthPnt`: perspective projection towards the fixed screen anchor.
    pub fn depth_pnt(point: Vec2, dp: i32) -> Vec2 {
        let anchor = Vec2::new(700.0, 266.0);
        let factor = (10.0 + dp as f32 * 0.025) * 0.1;
        (point - anchor) / factor + anchor
    }

    /// Screen-space sampling rect for one depth layer.
    pub fn depth_rect(dp: i32) -> LRect {
        LRect::from_points(
            depth_pnt(Vec2::new(-50.0, -50.0), dp),
            depth_pnt(
                Vec2::new(FINAL_WIDTH as f32 + 50.0, FINAL_HEIGHT as f32 + 50.0),
                dp,
            ),
        )
    }
}
mod point{
    use std::f32::consts::PI;
    use super::angle::{give_dir_for_90_degr_to_line, look_at_point};
    use super::scalar::lerp_f32;
    use super::vector::Vec2;

    /// C# `MoveToPoint`: normalized direction from `a` toward `b`, scaled by `amount`.
    pub fn move_to_point(a: Vec2, b: Vec2, amount: f32) -> Vec2 {
        let delta = b - a;
        let diagonal = delta.length();
        let direction = if diagonal > 0.0 {
            delta / diagonal
        } else {
            Vec2::new(0.0, 1.0)
        };
        direction * amount
    }

    /// C# `CorrectPerp`.
    pub fn correct_perp(dir: Vec2) -> Vec2 {
        give_dir_for_90_degr_to_line(-dir + Vec2::new(0.001, -0.001), dir)
    }

    pub fn lerp_vector(a: Vec2, b: Vec2, amount: f32) -> Vec2 {
        Vec2::new(lerp_f32(a.x, b.x, amount), lerp_f32(a.y, b.y, amount))
    }

    /// C# `Bezier`, using the same nested lerp construction.
    pub fn bezier(a: Vec2, control_a: Vec2, b: Vec2, control_b: Vec2, f: f32) -> Vec2 {
        let middle = lerp_vector(control_a, control_b, f);
        let control_a = lerp_vector(a, control_a, f);
        let control_b = lerp_vector(control_b, b, f);
        let control_a = lerp_vector(control_a, middle, f);
        let control_b = lerp_vector(middle, control_b, f);
        lerp_vector(control_a, control_b, f)
    }

    pub fn distance_f64(a: Vec2, b: Vec2) -> f64 {
        (a.x as f64 - b.x as f64).hypot(a.y as f64 - b.y as f64)
    }

    pub fn distance_f64_pair(a: (f64, f64), b: (f64, f64)) -> f64 {
        (a.0 - b.0).hypot(a.1 - b.1)
    }

    /// C# `rotatePnt`: rotate a point about the origin by `ang` degrees.
    pub fn rotate_pnt(pnt: Vec2, ang: f32) -> Vec2 {
        let ang = (ang + look_at_point(Vec2::ZERO, pnt) - 90.0) * PI / 180.0;
        let dist = (pnt.x * pnt.x + pnt.y * pnt.y).sqrt();
        Vec2::new(ang.cos() * dist, ang.sin() * dist)
    }

    /// C# `rotatePntFromOrigo`.
    pub fn rotate_pnt_from_origo(pnt: Vec2, org: Vec2, rotat: f32) -> Vec2 {
        let real_dir = look_at_point(org, pnt);
        let diagonal = pnt.distance(org);
        let new_dir = real_dir - rotat;
        org + Vec2::from_clockwise_degrees(new_dir) * diagonal
    }

    /// C# `rotateRectAroundPoint`; the rectangle is given as floating-point bounds.
    pub fn rotate_rect_around_point(
        l: f32,
        t: f32,
        r: f32,
        b: f32,
        pt: Vec2,
        ang: f32,
    ) -> [Vec2; 4] {
        let tl = rotate_pnt(Vec2::new(l, t), ang);
        let tr = rotate_pnt(Vec2::new(r, t), ang);
        let br = rotate_pnt(Vec2::new(r, b), ang);
        let bl = rotate_pnt(Vec2::new(l, b), ang);
        [pt + tl, pt + tr, pt + br, pt + bl]
    }

}
mod quad{
    use super::angle::give_dir_for_90_degr_to_line;
    use super::vector::Vec2;

    pub fn quad_center(quad: [Vec2; 4]) -> Vec2 {
        (quad[0] + quad[1] + quad[2] + quad[3]) / 4.0
    }

    /// C# `rotateToQuad`, with floating-point rectangle bounds.
    pub fn rotate_to_quad(l: f32, t: f32, r: f32, b: f32, deg: f32) -> [Vec2; 4] {
        rotate_to_quad_by_dir(l, t, r, b, Vec2::from_clockwise_degrees(deg))
    }

    /// `rotateToQuadLB`: rotate a rectangle by an already normalized direction.
    pub fn rotate_to_quad_by_dir(l: f32, t: f32, r: f32, b: f32, dir: Vec2) -> [Vec2; 4] {
        let mid = Vec2::new((l + r) * 0.5, (t + b) * 0.5);
        let tlr = dir * ((b - t) * 0.5);
        let top = mid + tlr;
        let bottom = mid - tlr;
        let side = give_dir_for_90_degr_to_line(-dir, dir) * ((r - l) * 0.5);
        [top + side, top - side, bottom - side, bottom + side]
    }

    /// C# `rotateToQuadLB`, which uses the LB perpendicular helper.
    pub fn rotate_to_quad_lb(l: f32, t: f32, r: f32, b: f32, dir: Vec2) -> [Vec2; 4] {
        let mid = Vec2::new((l + r) * 0.5, (t + b) * 0.5);
        let tlr = dir * ((b - t) * 0.5);
        let top = mid + tlr;
        let bottom = mid - tlr;
        let side = super::angle::give_dir_for_90_degr_to_line_lb(-dir, dir) * ((r - l) * 0.5);
        [top + side, top - side, bottom - side, bottom + side]
    }

    /// C# `rotateToQuadFix`, including its special-cased cardinal angles.
    pub fn rotate_to_quad_fix(l: f32, t: f32, r: f32, b: f32, deg: f32) -> [Vec2; 4] {
        let angle = deg.rem_euclid(360.0);
        let mid = Vec2::new((l + r) * 0.5, (t + b) * 0.5);
        let half_width = (r - l) * 0.5;
        let half_height = (b - t) * 0.5;
        if angle == 0.0 {
            [
                Vec2::new(l, t),
                Vec2::new(r, t),
                Vec2::new(r, b),
                Vec2::new(l, b),
            ]
        } else if angle == 180.0 {
            [
                Vec2::new(r, b),
                Vec2::new(l, b),
                Vec2::new(l, t),
                Vec2::new(r, t),
            ]
        } else if angle == 90.0 {
            [
                mid + Vec2::new(-half_height, half_width),
                mid + Vec2::new(-half_height, -half_width),
                mid + Vec2::new(half_height, -half_width),
                mid + Vec2::new(half_height, half_width),
            ]
        } else if angle == 270.0 {
            [
                mid + Vec2::new(half_height, -half_width),
                mid + Vec2::new(half_height, half_width),
                mid + Vec2::new(-half_height, half_width),
                mid + Vec2::new(-half_height, -half_width),
            ]
        } else {
            rotate_to_quad(l, t, r, b, deg)
        }
    }

    /// A rectangle centered on a rounded point, rotated with `rotateToQuad`.
    pub fn quad_around(center: Vec2, half: Vec2, deg: f32) -> [Vec2; 4] {
        let center = Vec2::new(center.x.round(), center.y.round());
        rotate_to_quad(
            center.x - half.x,
            center.y - half.y,
            center.x + half.x,
            center.y + half.y,
            deg,
        )
    }

    /// Same as [`quad_around`] but uses [`rotate_to_quad_fix`].
    pub fn quad_around_fix(center: Vec2, half: Vec2, deg: f32) -> [Vec2; 4] {
        let center = Vec2::new(center.x.round(), center.y.round());
        rotate_to_quad_fix(
            center.x - half.x,
            center.y - half.y,
            center.x + half.x,
            center.y + half.y,
            deg,
        )
    }

    pub fn shift_quad(quad: [Vec2; 4], by: Vec2) -> [Vec2; 4] {
        quad.map(|point| point + by)
    }

    /// C# `flipQuadH`.
    pub fn flip_quad_h(quad: [Vec2; 4]) -> [Vec2; 4] {
        [quad[1], quad[0], quad[3], quad[2]]
    }

    /// C# `flipQuadV`.
    pub fn flip_quad_v(quad: [Vec2; 4]) -> [Vec2; 4] {
        [quad[2], quad[3], quad[0], quad[1]]
    }
}
mod slope {
    use super::rect::LRect;
    use super::vector::Vec2;

    /// The triangular area erased from slope-shaped material sprites.
    pub fn slope_triangle(geo: i32, dest: LRect) -> Option<(Vec2, Vec2, Vec2)> {
        let left = dest.l as f32;
        let top = dest.t as f32;
        let right = dest.r as f32;
        let bottom = dest.b as f32;
        match geo {
            2 => Some((
                Vec2::new(right, bottom),
                Vec2::new(left, top),
                Vec2::new(right, top),
            )),
            3 => Some((
                Vec2::new(left, bottom),
                Vec2::new(right, top),
                Vec2::new(left, top),
            )),
            4 => Some((
                Vec2::new(right, top),
                Vec2::new(left, bottom),
                Vec2::new(right, bottom),
            )),
            5 => Some((
                Vec2::new(left, top),
                Vec2::new(right, bottom),
                Vec2::new(left, bottom),
            )),
            _ => None,
        }
    }
}

mod rect{
    use super::quad::rotate_to_quad;
    use super::vector::Vec2;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct LRect {
        pub l: i32,
        pub t: i32,
        pub r: i32,
        pub b: i32,
    }

    impl LRect {
        pub fn size(self) -> (i32, i32) {
            (self.r - self.l, self.b - self.t)
        }

        pub fn center(self) -> Vec2 {
            Vec2::new(
                (self.l + self.r) as f32 * 0.5,
                (self.t + self.b) as f32 * 0.5,
            )
        }

        pub fn around(center: Vec2, half: Vec2) -> Self {
            Self::from_points(center - half, center + half)
        }

        pub fn rotated_quad(self, deg: f32) -> [Vec2; 4] {
            rotate_to_quad(
                self.l as f32,
                self.t as f32,
                self.r as f32,
                self.b as f32,
                deg,
            )
        }

        /// The rectangle's corners in clockwise order, starting at the top-left.
        pub fn quad(self) -> [Vec2; 4] {
            [
                Vec2::new(self.l as f32, self.t as f32),
                Vec2::new(self.r as f32, self.t as f32),
                Vec2::new(self.r as f32, self.b as f32),
                Vec2::new(self.l as f32, self.b as f32),
            ]
        }

        /// C# `vertFlipRect`: the same corners with the horizontal vertex order
        /// flipped. Used by effects that mirror a planted sprite.
        pub fn vert_flip_quad(self) -> [Vec2; 4] {
            [
                Vec2::new(self.r as f32, self.t as f32),
                Vec2::new(self.l as f32, self.t as f32),
                Vec2::new(self.l as f32, self.b as f32),
                Vec2::new(self.r as f32, self.b as f32),
            ]
        }

        pub fn from_points(a: Vec2, b: Vec2) -> Self {
            Self {
                l: a.x.round() as i32,
                t: a.y.round() as i32,
                r: b.x.round() as i32,
                b: b.y.round() as i32,
            }
        }

        pub fn from_size(width: usize, height: usize) -> Self {
            Self {
                l: 0,
                t: 0,
                r: width as i32,
                b: height as i32,
            }
        }

        /// A rect offset from a rounded point, like C#'s `rect(point, point) + rect(l, t, r, b)`.
        pub fn from_point_offset(point: Vec2, l: i32, t: i32, r: i32, b: i32) -> Self {
            let x = point.x.round() as i32;
            let y = point.y.round() as i32;
            Self {
                l: x + l,
                t: y + t,
                r: x + r,
                b: y + b,
            }
        }

        pub fn inflated(self, by: i32) -> Self {
            Self {
                l: self.l - by,
                t: self.t - by,
                r: self.r + by,
                b: self.b + by,
            }
        }

        pub fn translated(self, by: Vec2) -> Self {
            let x = by.x.round() as i32;
            let y = by.y.round() as i32;
            Self {
                l: self.l + x,
                t: self.t + y,
                r: self.r + x,
                b: self.b + y,
            }
        }

        pub fn shifted_x(self, dx: i32) -> Self {
            Self {
                l: self.l + dx,
                t: self.t,
                r: self.r + dx,
                b: self.b,
            }
        }

        /// Closest point inside the rectangle: C# `closestPntInRect`.
        pub fn closest_point(self, point: Vec2) -> Vec2 {
            Vec2::new(
                point.x.clamp(self.l as f32, self.r as f32),
                point.y.clamp(self.t as f32, self.b as f32),
            )
        }
    }

}
mod scalar{
    /// The f32 scalar lerp used by the renderer.
    ///
    /// Kept separate from [`lerp_f64`]: the two preserve the exact floating-point
    /// operation orders used by their original call sites.
    pub fn lerp_f32(a: f32, b: f32, amount: f32) -> f32 {
        let amount = amount.clamp(0.0, 1.0);
        let value = a + amount * (b - a);
        value.clamp(a.min(b), a.max(b))
    }

    /// The f64 scalar lerp used by soft props (C# `lerp`, including its swap path).
    pub fn lerp_f64(mut a: f64, mut b: f64, amount: f64) -> f64 {
        let mut value = amount.clamp(0.0, 1.0);
        if b < a {
            std::mem::swap(&mut a, &mut b);
            value = 1.0 - value;
        }
        (a + (b - a) * value).clamp(a, b)
    }

    /// C# `LingoNumber.integer`: round half away from zero.
    pub fn lingo_integer(value: f32) -> i32 {
        value.round() as i32
    }

    /// C# `((dist / length) + 0.4999).integer`.
    pub fn steps(distance: f32, segment: f32) -> i32 {
        lingo_integer(distance / segment + 0.4999)
    }

    pub fn map_range(a1: f32, a2: f32, b1: f32, b2: f32, value: f32) -> f32 {
        b1 + (value - a1) * (b2 - b1) / (a2 - a1)
    }

    pub fn sign(value: f32) -> f32 {
        if value > 0.0 {
            1.0
        } else if value < 0.0 {
            -1.0
        } else {
            0.0
        }
    }

    pub fn max_abs(a: f32, b: f32) -> f32 {
        if a.abs() > b.abs() { a } else { b }
    }

    /// C# `SphereDepth`.
    pub fn sphere_depth(radius: f32, depth: f32) -> f32 {
        if depth == 0.0 {
            radius
        } else if depth > radius {
            0.0
        } else {
            (radius.powi(2) - depth.powi(2)).sqrt()
        }
    }

}
mod tile{
    use super::vector::{IVec2, Vec2};

    pub const TILE_SIZE: usize = 20;

    /// Pixel position of a tile's top-left corner.
    pub fn tile_origin(pos: impl Into<Vec2>) -> Vec2 {
        pos.into() * TILE_SIZE as f32
    }

    /// Center of a tile in screen pixels. Accepts both integer and float tile
    /// coordinates so layers and effects share one implementation.
    pub fn tile_center(pos: impl Into<Vec2>) -> Vec2 {
        let half = TILE_SIZE as f32 * 0.5;
        pos.into() * TILE_SIZE as f32 + Vec2::new(half, half)
    }

    /// C# `giveGridPos`: pixel position to 0-based tile coordinate.
    pub fn grid_pos(pos: Vec2) -> IVec2 {
        let tile = TILE_SIZE as f32;
        IVec2::new(
            (pos.x / tile + 0.4999).round() as i32 - 1,
            (pos.y / tile + 0.4999).round() as i32 - 1,
        )
    }

}
mod vector{
    use std::f32::consts::PI;
    use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct Vector2<T> {
        pub x: T,
        pub y: T,
    }

    pub type Vec2 = Vector2<f32>;
    pub type IVec2 = Vector2<i32>;
    pub type UVec2 = Vector2<usize>;

    impl<T> Vector2<T> {
        pub const fn new(x: T, y: T) -> Self {
            Self { x, y }
        }
    }

    impl From<Vector2<i32>> for Vector2<f32> {
        fn from(value: Vector2<i32>) -> Self {
            Self::new(value.x as f32, value.y as f32)
        }
    }

    impl Vector2<f32> {
        pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

        pub fn length_squared(self) -> f32 {
            self.x * self.x + self.y * self.y
        }

        pub fn length(self) -> f32 {
            self.length_squared().sqrt()
        }

        /// Builds a screen-space direction vector: 0 degrees points up, angles increase clockwise.
        pub fn from_clockwise_degrees(deg: f32) -> Self {
            let rad = -2.0 * PI * ((deg + 90.0) / 360.0);
            Self::new(-rad.cos(), rad.sin())
        }

        /// Same convention as [`Self::from_clockwise_degrees`], but the input is radians.
        pub fn from_clockwise_radians(rad: f32) -> Self {
            Self::new(rad.sin(), -rad.cos())
        }

        pub fn distance(self, other: Self) -> f32 {
            (self - other).length_squared().sqrt()
        }

        pub fn dot(self, other: Self) -> f32 {
            self.x * other.x + self.y * other.y
        }

        pub fn cross(self, other: Self) -> f32 {
            self.x * other.y - self.y * other.x
        }
    }

    impl Vector2<i32> {
        pub const ZERO: Self = Self { x: 0, y: 0 };
    }

    impl Vector2<usize> {
        pub const ZERO: Self = Self { x: 0, y: 0 };

        pub(crate) fn checked_mul(&self, rhs: usize) -> Option<Self> {
            Some(Self::new(
                self.x.checked_mul(rhs)?,
                self.y.checked_mul(rhs)?,
            ))
        }
    }

    impl<T: Add<Output = T>> Add for Vector2<T> {
        type Output = Self;

        fn add(self, rhs: Self) -> Self::Output {
            Self::new(self.x + rhs.x, self.y + rhs.y)
        }
    }

    impl<T: AddAssign> AddAssign for Vector2<T> {
        fn add_assign(&mut self, rhs: Self) {
            self.x += rhs.x;
            self.y += rhs.y;
        }
    }

    impl<T: Sub<Output = T>> Sub for Vector2<T> {
        type Output = Self;

        fn sub(self, rhs: Self) -> Self::Output {
            Self::new(self.x - rhs.x, self.y - rhs.y)
        }
    }

    impl<T: SubAssign> SubAssign for Vector2<T> {
        fn sub_assign(&mut self, rhs: Self) {
            self.x -= rhs.x;
            self.y -= rhs.y;
        }
    }

    impl<T: Copy + Mul<Output = T>> Mul<T> for Vector2<T> {
        type Output = Self;

        fn mul(self, rhs: T) -> Self::Output {
            Self::new(self.x * rhs, self.y * rhs)
        }
    }

    impl<T: Copy + Div<Output = T>> Div<T> for Vector2<T> {
        type Output = Self;

        fn div(self, rhs: T) -> Self::Output {
            Self::new(self.x / rhs, self.y / rhs)
        }
    }

    impl<T: Neg<Output = T>> Neg for Vector2<T> {
        type Output = Self;

        fn neg(self) -> Self::Output {
            Self::new(-self.x, -self.y)
        }
    }

}

#[cfg(test)]
mod tests{
    use super::*;

    #[test]
    fn scalar_lerps_preserve_endpoints_and_clamp() {
        assert_eq!(lerp_f32(10.0, 20.0, 0.0), 10.0);
        assert_eq!(lerp_f32(10.0, 20.0, 1.0), 20.0);
        assert_eq!(lerp_f32(10.0, 20.0, 0.5), 15.0);
        assert_eq!(lerp_f32(20.0, 10.0, 0.5), 15.0);
        assert_eq!(lerp_f32(10.0, 20.0, 2.0), 20.0);

        assert_eq!(lerp_f64(20.0, 10.0, 0.5), 15.0);
        assert_eq!(lerp_f64(10.0, 20.0, -1.0), 10.0);
    }

    #[test]
    fn rotate_to_quad_fix_keeps_the_cardinal_branches() {
        assert_eq!(
            rotate_to_quad_fix(0.0, 0.0, 10.0, 10.0, 90.0),
            [
                Vec2::new(0.0, 10.0),
                Vec2::new(0.0, 0.0),
                Vec2::new(10.0, 0.0),
                Vec2::new(10.0, 10.0),
            ]
        );
        // Current Lingo-port behavior: negative angles are normalized with rem_euclid.
        assert_eq!(
            rotate_to_quad_fix(0.0, 0.0, 10.0, 10.0, -90.0),
            [
                Vec2::new(10.0, 0.0),
                Vec2::new(10.0, 10.0),
                Vec2::new(0.0, 10.0),
                Vec2::new(0.0, 0.0),
            ]
        );
    }

    #[test]
    fn tile_positions_convert_to_pixels() {
        assert_eq!(tile_origin(IVec2::new(3, 4)), Vec2::new(60.0, 80.0));
        assert_eq!(tile_center(IVec2::new(3, 4)), Vec2::new(70.0, 90.0));
        assert_eq!(grid_pos(Vec2::new(10.0, 10.0)), IVec2::new(0, 0));
        assert_eq!(grid_pos(Vec2::new(20.0, 40.0)), IVec2::new(0, 1));
    }

    #[test]
    fn rect_helpers_clamp_and_round_like_the_original_code() {
        let visible = LRect {
            l: -50,
            t: -100,
            r: 2050,
            b: 1100,
        };
        assert_eq!(
            visible.closest_point(Vec2::new(3000.0, 0.0)),
            Vec2::new(2050.0, 0.0)
        );
        assert_eq!(
            LRect::around(Vec2::new(0.4, 0.4), Vec2::new(2.5, 2.5)),
            LRect {
                l: -2,
                t: -2,
                r: 3,
                b: 3
            }
        );
    }

    #[test]
    fn vec_to_rad_matches_lingo() {
        assert_eq!(vec_to_rad(Vec2::new(1.0, 0.0)), 0.0);
        assert_eq!(vec_to_rad(Vec2::new(0.0, 1.0)), std::f32::consts::FRAC_PI_2);
        assert_eq!(
            vec_to_rad(Vec2::new(0.0, -1.0)),
            -std::f32::consts::FRAC_PI_2
        );
        assert_eq!(vec_to_rad(Vec2::new(-1.0, 0.0)), -std::f32::consts::PI);
    }

    #[test]
    fn effect_geometry_helpers_match_reference_conventions() {
        let quad = [
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(0.0, 10.0),
        ];
        assert_eq!(flip_quad_h(quad), [quad[1], quad[0], quad[3], quad[2]]);
        assert_eq!(flip_quad_v(quad), [quad[2], quad[3], quad[0], quad[1]]);

        let up = deg_to_vec_fac2(0.0, 1.0, 1.0);
        assert!(up.x.abs() < 1e-6);
        assert!((up.y + 1.0).abs() < 1e-6);

        let clockwise = rotate_pnt(Vec2::new(1.0, 0.0), 90.0);
        assert!(clockwise.x.abs() < 1e-6);
        assert!((clockwise.y - 1.0).abs() < 1e-6);

        let ccw = rotate_pnt_from_origo(Vec2::new(1.0, 0.0), Vec2::ZERO, 90.0);
        assert!(ccw.x.abs() < 1e-6);
        assert!((ccw.y + 1.0).abs() < 1e-6);
    }

    #[test]
    fn slope_triangle_and_rect_shift_match_geometry() {
        let rect = LRect {
            l: 10,
            t: 20,
            r: 30,
            b: 40,
        };
        assert_eq!(
            rect.shifted_x(7),
            LRect {
                l: 17,
                t: 20,
                r: 37,
                b: 40
            }
        );
        assert_eq!(slope_triangle(1, rect), None);
        assert_eq!(
            slope_triangle(2, rect),
            Some((
                Vec2::new(30.0, 40.0),
                Vec2::new(10.0, 20.0),
                Vec2::new(30.0, 20.0)
            ))
        );
    }

}

pub use angle::{
    deg_to_vec_fac2, give_dir_for_90_degr_to_line, give_dir_for_90_degr_to_line_lb, look_at_point,
    vec_to_rad,
};
pub use camera::{FINAL_HEIGHT, FINAL_WIDTH, depth_pnt, depth_rect};
pub use point::{
    bezier, correct_perp, distance_f64, distance_f64_pair, lerp_vector, move_to_point,
    rotate_pnt, rotate_pnt_from_origo, rotate_rect_around_point,
};
pub use quad::{
    flip_quad_h, flip_quad_v, quad_around, quad_around_fix, quad_center, rotate_to_quad,
    rotate_to_quad_by_dir, rotate_to_quad_fix, rotate_to_quad_lb, shift_quad,
};
pub use rect::LRect;
pub use slope::slope_triangle;
pub use scalar::{
    lerp_f32, lerp_f64, lingo_integer, map_range, max_abs, sign, sphere_depth, steps,
};
pub use tile::{TILE_SIZE, grid_pos, tile_center, tile_origin};
pub use vector::{IVec2, UVec2, Vec2, Vector2};