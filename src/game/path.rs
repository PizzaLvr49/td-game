use bevy::prelude::*;
use bevy_prototype_lyon::prelude::*;

#[derive(Debug, Component)]
pub struct PathComponent(Vec<Vec2>);

impl PathComponent {
    pub fn new(points: Vec<Vec2>) -> Self {
        Self(points)
    }

    pub fn total_length(&self) -> f32 {
        self.0.windows(2).map(|w| (w[1] - w[0]).length()).sum()
    }

    pub fn get_point_at_distance(&self, distance: f32) -> Vec2 {
        let total = self.total_length();
        if total == 0.0 {
            return self.0.first().copied().unwrap_or_default();
        }
        let t = (distance / total).clamp(0.0, 1.0);
        self.get_point_normalized(t)
    }

    pub fn get_point_normalized(&self, t: f32) -> Vec2 {
        let points = &self.0;
        if points.is_empty() {
            return Vec2::ZERO;
        }
        if points.len() == 1 {
            return points[0];
        }

        let t = t.clamp(0.0, 1.0);

        let segments = points.len() - 1;
        let scaled_t = t * segments as f32;
        let index = scaled_t.floor() as usize;
        let local_t = scaled_t - index as f32;

        if index >= segments {
            return points[segments];
        }
        points[index].lerp(points[index + 1], local_t)
    }
}

pub fn setup_path(mut commands: Commands) {
    commands.spawn(Camera2d);

    let points = vec![
        Vec2::new(-300.0, 0.0),
        Vec2::new(-100.0, 100.0),
        Vec2::new(100.0, -100.0),
        Vec2::new(300.0, 0.0),
    ];
    commands.spawn(PathComponent::new(points.clone()));

    let mut path = ShapePath::new().move_to(points[0]);

    for i in 0..points.len() - 1 {
        let p0 = if i > 0 { points[i - 1] } else { points[i] };
        let p1 = points[i];
        let p2 = points[i + 1];
        let p3 = if i + 2 < points.len() {
            points[i + 2]
        } else {
            points[i + 1]
        };

        let ctrl1 = p1 + (p2 - p0) / 6.0;
        let ctrl2 = p2 - (p3 - p1) / 6.0;

        path = path.cubic_bezier_to(ctrl1, ctrl2, p2);
    }

    let shape = ShapeBuilder::new()
        .add(&path)
        .stroke((Color::WHITE, 20.0))
        .build();

    commands.spawn(shape);
}
