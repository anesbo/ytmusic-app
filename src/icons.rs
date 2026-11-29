//! Crisp Lucide-style GPU vector icon library rendered directly via `egui::Painter`.
//! Eliminates ALL broken unicode/emoji tofu boxes on Windows and delivers razor-sharp UI icons!

use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Home,
    Compass,
    Radio,
    Sparkles,
    Library,
    BarChart,
    Download,
    Settings,
    Heart,
    HeartFilled,
    Play,
    Pause,
    SkipBack,
    SkipForward,
    Shuffle,
    Repeat,
    RepeatOne,
    VolumeHigh,
    VolumeMuted,
    Search,
    ArrowLeft,
    ArrowRight,
    ChevronLeft,
    ChevronRight,
    ChevronDown,
    ChevronUp,
    Plus,
    Close,
    Minimize,
    Maximize,
    Restore,
    Pin,
    Sliders,
    Dices,
    ListMusic,
    Disc,
    Trash,
    MoveTop,
    MoveUp,
    MoveDown,
    SidebarToggle,
    Refresh,
    Check,
    User,
    Star,
    Moon,
    Scissors,
    MicOff,
    CloudRain,
    MiniPlayer,
    Island,
    Tv,
    Flame,
    Clock,
    Award,
    Folder,
    Share,
    Edit,
}

pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let u = s / 24.0; // normalized 24x24 Lucide coordinate space
    let pt = |x: f32, y: f32| Pos2::new(c.x + (x - 12.0) * u, c.y + (y - 12.0) * u);
    let sw = (1.75_f32 * (s / 18.0).clamp(0.75, 1.35)).max(1.3_f32);
    let st = Stroke::new(sw, color);

    match icon {
        Icon::Home => {
            painter.add(Shape::line(vec![pt(3.0, 10.5), pt(12.0, 3.0), pt(21.0, 10.5)], st));
            painter.add(Shape::line(vec![pt(5.0, 9.5), pt(5.0, 20.0), pt(19.0, 20.0), pt(19.0, 9.5)], st));
            painter.add(Shape::line(vec![pt(9.5, 20.0), pt(9.5, 13.5), pt(14.5, 13.5), pt(14.5, 20.0)], st));
        }
        Icon::Compass => {
            painter.circle_stroke(c, 9.0 * u, st);
            let poly = vec![pt(16.0, 8.0), pt(14.0, 14.0), pt(8.0, 16.0), pt(10.0, 10.0)];
            painter.add(Shape::closed_line(poly, st));
        }
        Icon::Radio => {
            painter.circle_filled(c, 2.2 * u, color);
            for (r, deg) in [(5.5_f32, 0.75_f32), (9.0_f32, 0.82_f32)] {
                arc(painter, c, r * u, -deg, deg, st);
                arc(painter, c, r * u, std::f32::consts::PI - deg, std::f32::consts::PI + deg, st);
            }
        }
        Icon::Sparkles => {
            let star = vec![
                pt(12.0, 3.0), pt(14.0, 10.0), pt(21.0, 12.0), pt(14.0, 14.0),
                pt(12.0, 21.0), pt(10.0, 14.0), pt(3.0, 12.0), pt(10.0, 10.0),
            ];
            painter.add(Shape::closed_line(star, st));
            painter.circle_filled(pt(18.5, 5.5), 1.3 * u, color);
        }
        Icon::Library => {
            painter.line_segment([pt(4.5, 5.0), pt(4.5, 19.0)], st);
            painter.line_segment([pt(9.0, 5.0), pt(9.0, 19.0)], st);
            painter.line_segment([pt(13.5, 5.0), pt(13.5, 19.0)], st);
            painter.line_segment([pt(17.0, 5.5), pt(20.5, 18.8)], st);
        }
        Icon::BarChart => {
            painter.line_segment([pt(6.0, 19.0), pt(6.0, 12.0)], Stroke::new(sw * 1.4, color));
            painter.line_segment([pt(12.0, 19.0), pt(12.0, 5.0)], Stroke::new(sw * 1.4, color));
            painter.line_segment([pt(18.0, 19.0), pt(18.0, 9.0)], Stroke::new(sw * 1.4, color));
        }
        Icon::Download => {
            painter.line_segment([pt(12.0, 4.0), pt(12.0, 15.0)], st);
            painter.add(Shape::line(vec![pt(7.5, 11.0), pt(12.0, 15.5), pt(16.5, 11.0)], st));
            painter.add(Shape::line(vec![pt(4.5, 16.5), pt(4.5, 19.5), pt(19.5, 19.5), pt(19.5, 16.5)], st));
        }
        Icon::Settings => {
            painter.circle_stroke(c, 3.2 * u, st);
            painter.circle_stroke(c, 7.6 * u, Stroke::new(sw * 0.95, color));
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let p1 = Pos2::new(c.x + a.cos() * 7.6 * u, c.y + a.sin() * 7.6 * u);
                let p2 = Pos2::new(c.x + a.cos() * 10.2 * u, c.y + a.sin() * 10.2 * u);
                painter.line_segment([p1, p2], st);
            }
        }
        Icon::Heart | Icon::HeartFilled => {
            let pts = vec![
                pt(12.0, 20.0), pt(4.2, 12.6), pt(3.6, 8.6), pt(5.8, 5.5),
                pt(9.3, 5.3), pt(12.0, 8.0), pt(14.7, 5.3), pt(18.2, 5.5),
                pt(20.4, 8.6), pt(19.8, 12.6),
            ];
            if icon == Icon::HeartFilled {
                // Two convex lobes + bottom triangle for clean filled heart
                painter.circle_filled(pt(8.0, 8.7), 4.1 * u, color);
                painter.circle_filled(pt(16.0, 8.7), 4.1 * u, color);
                painter.add(Shape::convex_polygon(
                    vec![pt(4.3, 10.2), pt(19.7, 10.2), pt(12.0, 19.8)],
                    color,
                    Stroke::NONE,
                ));
            } else {
                painter.add(Shape::closed_line(pts, st));
            }
        }
        Icon::Play => {
            let tri = vec![pt(7.2, 4.8), pt(19.2, 12.0), pt(7.2, 19.2)];
            painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        Icon::Pause => {
            let r1 = Rect::from_min_max(pt(6.0, 5.0), pt(10.0, 19.0));
            let r2 = Rect::from_min_max(pt(14.0, 5.0), pt(18.0, 19.0));
            painter.rect_filled(r1, CornerRadius::same(2), color);
            painter.rect_filled(r2, CornerRadius::same(2), color);
        }
        Icon::SkipBack => {
            painter.line_segment([pt(5.5, 5.5), pt(5.5, 18.5)], Stroke::new(sw * 1.2, color));
            let tri = vec![pt(18.0, 5.5), pt(8.5, 12.0), pt(18.0, 18.5)];
            painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        Icon::SkipForward => {
            painter.line_segment([pt(18.5, 5.5), pt(18.5, 18.5)], Stroke::new(sw * 1.2, color));
            let tri = vec![pt(6.0, 5.5), pt(15.5, 12.0), pt(6.0, 18.5)];
            painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        Icon::Shuffle => {
            painter.add(Shape::line(vec![pt(4.0, 17.0), pt(9.0, 17.0), pt(15.0, 7.0), pt(20.0, 7.0)], st));
            painter.add(Shape::line(vec![pt(4.0, 7.0), pt(9.0, 7.0), pt(15.0, 17.0), pt(20.0, 17.0)], st));
            painter.add(Shape::line(vec![pt(17.5, 4.5), pt(20.0, 7.0), pt(17.5, 9.5)], st));
            painter.add(Shape::line(vec![pt(17.5, 14.5), pt(20.0, 17.0), pt(17.5, 19.5)], st));
        }
        Icon::Repeat | Icon::RepeatOne => {
            painter.add(Shape::line(vec![pt(4.5, 11.0), pt(4.5, 7.5), pt(19.0, 7.5)], st));
            painter.add(Shape::line(vec![pt(16.5, 5.0), pt(19.2, 7.5), pt(16.5, 10.0)], st));
            painter.add(Shape::line(vec![pt(19.5, 13.0), pt(19.5, 16.5), pt(5.0, 16.5)], st));
            painter.add(Shape::line(vec![pt(7.5, 14.0), pt(4.8, 16.5), pt(7.5, 19.0)], st));
            if icon == Icon::RepeatOne {
                painter.circle_filled(c, 2.0 * u, color);
            }
        }
        Icon::VolumeHigh => {
            let spk = vec![pt(4.0, 9.5), pt(8.5, 9.5), pt(13.0, 5.5), pt(13.0, 18.5), pt(8.5, 14.5), pt(4.0, 14.5)];
            painter.add(Shape::closed_line(spk, st));
            arc(painter, pt(13.5, 12.0), 3.6 * u, -0.7, 0.7, st);
            arc(painter, pt(13.5, 12.0), 6.5 * u, -0.78, 0.78, st);
        }
        Icon::VolumeMuted => {
            let spk = vec![pt(4.0, 9.5), pt(8.5, 9.5), pt(13.0, 5.5), pt(13.0, 18.5), pt(8.5, 14.5), pt(4.0, 14.5)];
            painter.add(Shape::closed_line(spk, st));
            painter.line_segment([pt(16.0, 9.0), pt(21.0, 15.0)], st);
            painter.line_segment([pt(21.0, 9.0), pt(16.0, 15.0)], st);
        }
        Icon::Search => {
            painter.circle_stroke(pt(10.8, 10.8), 6.2 * u, st);
            painter.line_segment([pt(15.4, 15.4), pt(20.0, 20.0)], st);
        }
        Icon::ArrowLeft => {
            painter.line_segment([pt(19.0, 12.0), pt(5.5, 12.0)], st);
            painter.add(Shape::line(vec![pt(11.0, 6.5), pt(5.5, 12.0), pt(11.0, 17.5)], st));
        }
        Icon::ArrowRight => {
            painter.line_segment([pt(5.0, 12.0), pt(18.5, 12.0)], st);
            painter.add(Shape::line(vec![pt(13.0, 6.5), pt(18.5, 12.0), pt(13.0, 17.5)], st));
        }
        Icon::ChevronLeft => {
            painter.add(Shape::line(vec![pt(15.0, 6.0), pt(9.0, 12.0), pt(15.0, 18.0)], st));
        }
        Icon::ChevronRight => {
            painter.add(Shape::line(vec![pt(9.0, 6.0), pt(15.0, 12.0), pt(9.0, 18.0)], st));
        }
        Icon::ChevronDown => {
            painter.add(Shape::line(vec![pt(6.0, 9.0), pt(12.0, 15.0), pt(18.0, 9.0)], st));
        }
        Icon::ChevronUp => {
            painter.add(Shape::line(vec![pt(6.0, 15.0), pt(12.0, 9.0), pt(18.0, 15.0)], st));
        }
        Icon::Plus => {
            painter.line_segment([pt(12.0, 5.0), pt(12.0, 19.0)], st);
            painter.line_segment([pt(5.0, 12.0), pt(19.0, 12.0)], st);
        }
        Icon::Close => {
            painter.line_segment([pt(6.0, 6.0), pt(18.0, 18.0)], st);
            painter.line_segment([pt(18.0, 6.0), pt(6.0, 18.0)], st);
        }
        Icon::Minimize => {
            painter.line_segment([pt(5.0, 12.0), pt(19.0, 12.0)], st);
        }
        Icon::Maximize => {
            painter.rect_stroke(Rect::from_min_max(pt(5.5, 5.5), pt(18.5, 18.5)), CornerRadius::same(2), st, egui::StrokeKind::Inside);
        }
        Icon::Restore => {
            painter.rect_stroke(Rect::from_min_max(pt(5.0, 8.0), pt(15.5, 18.5)), CornerRadius::same(2), st, egui::StrokeKind::Inside);
            painter.add(Shape::line(vec![pt(8.5, 8.0), pt(8.5, 5.0), pt(19.0, 5.0), pt(19.0, 15.5), pt(15.5, 15.5)], st));
        }
        Icon::Pin => {
            painter.line_segment([pt(12.0, 14.0), pt(12.0, 21.0)], st);
            painter.add(Shape::closed_line(vec![pt(7.0, 14.0), pt(17.0, 14.0), pt(15.0, 9.5), pt(15.0, 4.5), pt(9.0, 4.5), pt(9.0, 9.5)], st));
        }
        Icon::Sliders => {
            for (y, kx) in [(6.5_f32, 9.0_f32), (12.0, 15.5), (17.5, 10.5)] {
                painter.line_segment([pt(4.0, y), pt(20.0, y)], st);
                painter.circle_filled(pt(kx, y), 2.3 * u, color);
            }
        }
        Icon::Dices => {
            painter.rect_stroke(Rect::from_min_max(pt(4.5, 4.5), pt(19.5, 19.5)), CornerRadius::same(4), st, egui::StrokeKind::Inside);
            for (dx, dy) in [(8.5, 8.5), (15.5, 8.5), (12.0, 12.0), (8.5, 15.5), (15.5, 15.5)] {
                painter.circle_filled(pt(dx, dy), 1.35 * u, color);
            }
        }
        Icon::ListMusic => {
            painter.line_segment([pt(4.0, 6.5), pt(15.0, 6.5)], st);
            painter.line_segment([pt(4.0, 11.5), pt(13.0, 11.5)], st);
            painter.line_segment([pt(4.0, 16.5), pt(10.0, 16.5)], st);
            painter.line_segment([pt(18.0, 6.5), pt(18.0, 16.5)], st);
            painter.circle_filled(pt(16.0, 17.0), 2.4 * u, color);
        }
        Icon::Disc => {
            painter.circle_stroke(c, 8.8 * u, st);
            painter.circle_stroke(c, 2.6 * u, st);
        }
        Icon::Trash => {
            painter.line_segment([pt(4.5, 6.5), pt(19.5, 6.5)], st);
            painter.add(Shape::line(vec![pt(9.0, 6.5), pt(9.0, 4.2), pt(15.0, 4.2), pt(15.0, 6.5)], st));
            painter.add(Shape::line(vec![pt(6.5, 6.5), pt(7.5, 19.5), pt(16.5, 19.5), pt(17.5, 6.5)], st));
        }
        Icon::MoveTop => {
            painter.line_segment([pt(5.5, 5.0), pt(18.5, 5.0)], st);
            painter.line_segment([pt(12.0, 19.5), pt(12.0, 8.5)], st);
            painter.add(Shape::line(vec![pt(7.5, 13.0), pt(12.0, 8.5), pt(16.5, 13.0)], st));
        }
        Icon::MoveUp => {
            painter.line_segment([pt(12.0, 19.0), pt(12.0, 5.5)], st);
            painter.add(Shape::line(vec![pt(7.0, 10.5), pt(12.0, 5.5), pt(17.0, 10.5)], st));
        }
        Icon::MoveDown => {
            painter.line_segment([pt(12.0, 5.0), pt(12.0, 18.5)], st);
            painter.add(Shape::line(vec![pt(7.0, 13.5), pt(12.0, 18.5), pt(17.0, 13.5)], st));
        }
        Icon::SidebarToggle => {
            painter.rect_stroke(Rect::from_min_max(pt(4.0, 4.5), pt(20.0, 19.5)), CornerRadius::same(3), st, egui::StrokeKind::Inside);
            painter.line_segment([pt(9.5, 4.5), pt(9.5, 19.5)], st);
        }
        Icon::Refresh => {
            arc(painter, c, 7.5 * u, -2.5, 1.9, st);
            painter.add(Shape::line(vec![pt(16.5, 4.5), pt(19.5, 7.0), pt(16.0, 9.0)], st));
        }
        Icon::Check => {
            painter.add(Shape::line(vec![pt(5.0, 12.5), pt(10.0, 17.5), pt(19.5, 7.0)], st));
        }
        Icon::User => {
            painter.circle_stroke(pt(12.0, 8.2), 3.8 * u, st);
            arc(painter, pt(12.0, 21.5), 7.2 * u, -std::f32::consts::PI + 0.35, -0.35, st);
        }
        Icon::Star => {
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let r = if i % 2 == 0 { 8.5 * u } else { 3.8 * u };
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                pts.push(Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r));
            }
            painter.add(Shape::closed_line(pts, st));
        }
        Icon::Moon => {
            arc(painter, c, 7.8 * u, 0.5, 4.4, st);
            arc(painter, pt(15.2, 9.0), 6.2 * u, 1.2, 3.8, st);
        }
        Icon::Scissors => {
            painter.circle_stroke(pt(7.0, 7.5), 2.5 * u, st);
            painter.circle_stroke(pt(7.0, 16.5), 2.5 * u, st);
            painter.line_segment([pt(9.0, 9.0), pt(19.5, 17.0)], st);
            painter.line_segment([pt(9.0, 15.0), pt(19.5, 7.0)], st);
        }
        Icon::MicOff => {
            painter.rect_stroke(Rect::from_min_max(pt(9.0, 4.5), pt(15.0, 13.0)), CornerRadius::same(4), st, egui::StrokeKind::Inside);
            painter.line_segment([pt(12.0, 15.5), pt(12.0, 20.0)], st);
            painter.line_segment([pt(4.5, 4.5), pt(19.5, 19.5)], st);
        }
        Icon::CloudRain => {
            arc(painter, pt(11.0, 11.0), 5.0 * u, std::f32::consts::PI, std::f32::consts::TAU, st);
            painter.line_segment([pt(6.0, 13.5), pt(18.0, 13.5)], st);
            painter.line_segment([pt(8.5, 16.5), pt(7.5, 20.0)], st);
            painter.line_segment([pt(12.5, 16.5), pt(11.5, 20.0)], st);
            painter.line_segment([pt(16.5, 16.5), pt(15.5, 20.0)], st);
        }
        Icon::MiniPlayer => {
            painter.rect_stroke(Rect::from_min_max(pt(3.5, 5.0), pt(20.5, 19.0)), CornerRadius::same(3), st, egui::StrokeKind::Inside);
            painter.rect_filled(Rect::from_min_max(pt(11.5, 11.5), pt(18.5, 17.0)), CornerRadius::same(2), color);
        }
        Icon::Island => {
            painter.rect_stroke(Rect::from_min_max(pt(3.5, 8.0), pt(20.5, 16.0)), CornerRadius::same(8), st, egui::StrokeKind::Inside);
            painter.circle_filled(pt(8.0, 12.0), 1.8 * u, color);
            painter.line_segment([pt(12.5, 12.0), pt(17.5, 12.0)], st);
        }
        Icon::Tv => {
            painter.rect_stroke(Rect::from_min_max(pt(3.5, 6.0), pt(20.5, 17.0)), CornerRadius::same(3), st, egui::StrokeKind::Inside);
            painter.line_segment([pt(8.5, 20.0), pt(15.5, 20.0)], st);
        }
        Icon::Flame => {
            let pts = vec![
                pt(12.0, 3.5), pt(16.5, 9.5), pt(17.8, 14.5), pt(15.0, 19.2),
                pt(12.0, 20.2), pt(9.0, 19.2), pt(6.2, 14.5), pt(8.2, 9.0),
            ];
            painter.add(Shape::closed_line(pts, st));
        }
        Icon::Clock => {
            painter.circle_stroke(c, 8.5 * u, st);
            painter.add(Shape::line(vec![pt(12.0, 7.0), pt(12.0, 12.0), pt(15.8, 14.0)], st));
        }
        Icon::Award => {
            painter.circle_stroke(pt(12.0, 9.5), 5.5 * u, st);
            painter.add(Shape::line(vec![pt(8.5, 14.2), pt(7.5, 20.5), pt(12.0, 18.2), pt(16.5, 20.5), pt(15.5, 14.2)], st));
        }
        Icon::Folder => {
            let pts = vec![
                pt(3.5, 6.0), pt(9.5, 6.0), pt(11.5, 8.5), pt(20.5, 8.5),
                pt(20.5, 19.0), pt(3.5, 19.0),
            ];
            painter.add(Shape::closed_line(pts, st));
        }
        Icon::Share => {
            painter.circle_filled(pt(17.5, 6.0), 2.2 * u, color);
            painter.circle_filled(pt(6.5, 12.0), 2.2 * u, color);
            painter.circle_filled(pt(17.5, 18.0), 2.2 * u, color);
            painter.line_segment([pt(8.3, 11.0), pt(15.7, 7.0)], st);
            painter.line_segment([pt(8.3, 13.0), pt(15.7, 17.0)], st);
        }
        Icon::Edit => {
            painter.add(Shape::closed_line(vec![pt(4.5, 19.5), pt(5.5, 15.0), pt(15.8, 4.8), pt(19.2, 8.2), pt(9.0, 18.5)], st));
        }
    }
}

fn arc(painter: &Painter, center: Pos2, radius: f32, start: f32, end: f32, stroke: Stroke) {
    let steps = 16;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = start + (end - start) * (i as f32 / steps as f32);
            Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius)
        })
        .collect();
    painter.add(Shape::line(pts, stroke));
}

pub fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    size: f32,
    active: bool,
    accent: Color32,
    muted: Color32,
    hover_bg: Color32,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("ih"), resp.hovered(), 0.35);
    let bg = if active {
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 44)
    } else if hov > 0.01 {
        Color32::from_rgba_unmultiplied(hover_bg.r(), hover_bg.g(), hover_bg.b(), (hover_bg.a() as f32 * hov) as u8)
    } else {
        Color32::TRANSPARENT
    };
    if bg.a() > 0 {
        ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
    }
    let col = if active {
        accent
    } else if resp.hovered() {
        Color32::WHITE
    } else {
        muted
    };
    paint_icon(ui.painter(), rect.shrink(size * 0.22), icon, col);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip)
}
