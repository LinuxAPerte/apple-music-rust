//! One image of a page, to paint it again apart from the page.

use super::{IMAGE, ImageId, LayerList, PaintMark, ShapeInst, Snapshot};
use crate::geometry::{Rect, Vec2, vec2};
use crate::ui::Ui;

/// A picture as it was painted, without what held it.
#[derive(Clone, Copy, Debug)]
pub struct PaintedImage {
    /// Where it was, in points.
    pub rect: Rect,
    /// What it shows.
    pub image: ImageId,
    shape: ShapeInst,
}

impl LayerList {
    /// The pictures painted from `first` on that are seen at a point of theirs.
    fn pictures(&self, first: usize, ppp: f32) -> impl Iterator<Item = (PaintedImage, Rect)> + '_ {
        let area = move |r: [f32; 4]| Rect {
            min: vec2(r[0], r[1]) / ppp,
            max: vec2(r[2], r[3]) / ppp,
        };
        let painted = self.order[first.min(self.order.len())..].iter().filter(|o| !o.0);
        painted.filter_map(move |&(_, index, image)| {
            let shape = self.shapes[index as usize];
            let picture = PaintedImage { rect: area(shape.rect), image, shape };
            (shape.kind == IMAGE).then(|| (picture, area(shape.clip)))
        })
    }
}

impl Snapshot {
    /// The smallest picture under `point`, in points, with sides of `least` or
    /// more.
    pub fn picture_at(&self, point: Vec2, least: f32) -> Option<PaintedImage> {
        self.list
            .pictures(0, self.ppp)
            .filter(|(p, seen)| p.rect.contains(point) && seen.contains(point))
            .map(|(p, _)| p)
            .filter(|p| p.rect.width() >= least && p.rect.height() >= least)
            .min_by(|a, b| a.rect.width().total_cmp(&b.rect.width()))
    }
}

impl Ui<'_> {
    /// Where the image of `picture` is painted in this layer since `mark`, as
    /// large as it was. The nearest to where it was, if it is there twice.
    pub fn same_image(&self, mark: PaintMark, picture: &PaintedImage) -> Option<PaintedImage> {
        let paint = &self.ctx.paint;
        let center = picture.rect.center();
        let far = |p: &PaintedImage| (p.rect.center() - center).length();
        paint.layers[self.layer]
            .pictures(mark.order, paint.ppp)
            .filter(|(p, seen)| p.image == picture.image && seen.contains(p.rect.center()))
            .map(|(p, _)| p)
            .filter(|p| (p.rect.size() - picture.rect.size()).length() < 1.0)
            .min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// Paints `picture` where it was, the whole of it and nothing around.
    pub fn repaint(&mut self, picture: &PaintedImage) {
        let shape = ShapeInst { clip: picture.shape.rect, mask: 0, ..picture.shape };
        self.painter().push(shape, picture.image);
    }
}

#[cfg(test)]
mod tests {
    use crate::context::Context;
    use crate::prelude::*;
    use crate::widgets::panel::region;

    use super::*;

    const WINDOW: Rect = Rect { min: Vec2::ZERO, max: vec2(400.0, 300.0) };
    const CARD: Rect = Rect { min: vec2(20.0, 40.0), max: vec2(140.0, 160.0) };

    #[test]
    fn a_picture_is_found_where_it_went_and_painted_whole() {
        let mut ctx = Context::new();
        let show = |ui: &mut Ui, at: Rect, image: u32| {
            let uv = rect(0.0, 0.0, 1.0, 1.0);
            ui.painter().image(at, 8.0, ImageId(image), uv, Color::WHITE);
        };
        ctx.begin_frame(WINDOW.max, 2.0, 0.0, &[]);
        region(&mut ctx, "page", WINDOW, |ui| {
            show(ui, CARD, 3);
            show(ui, CARD.translate(vec2(130.0, 0.0)), 4);
        });
        ctx.end_frame();
        ctx.begin_frame(WINDOW.max, 2.0, 0.1, &[]);
        let card = ctx.last_painted(&["page"]).picture_at(vec2(60.0, 60.0), 100.0).unwrap();
        assert_eq!((card.rect, card.image), (CARD, ImageId(3)));
        region(&mut ctx, "page", WINDOW, |ui| {
            let mark = ui.paint_mark();
            assert!(ui.same_image(mark, &card).is_none());
            show(ui, CARD, 4);
            let small = Rect { max: vec2(60.0, 80.0), ..CARD };
            show(ui, small, 3);
            assert!(ui.same_image(mark, &card).is_none(), "another size");
            let away = CARD.translate(vec2(200.0, 0.0));
            show(ui, away.translate(vec2(0.0, 90.0)), 3);
            show(ui, away, 3);
            let found = ui.same_image(mark, &card).unwrap();
            assert_eq!(found.rect, away, "the nearest");
            ui.clip = Rect { max: vec2(300.0, 300.0), ..WINDOW };
            ui.repaint(&found);
            let last = *ui.ctx.paint.layers[ui.layer].shapes.last().unwrap();
            assert_eq!((last.clip, last.mask), (last.rect, 0));
        });
        ctx.end_frame();
    }
}
