use crate::decode::*;
use std::{
    collections::{BTreeMap, VecDeque},
    time::Instant,
};

pub type Key = (usize, u32);
pub fn key(p: &Packet) -> Option<Key> {
    p.report.id.map(|id| (usize::from(p.band == Band::Uat), id))
}
pub struct Track {
    pub data: Report,
    pub latest: Packet,
    pub count: u64,
    pub path: VecDeque<Point>,
    cpr: [Option<(Instant, Cpr)>; 2],
    position_at: Option<Instant>,
}
impl Track {
    pub fn name(&self) -> String {
        if self.data.call.is_empty() {
            format!("{:06X}", self.data.id.unwrap())
        } else {
            self.data.call.clone()
        }
    }
}
#[derive(Default)]
pub struct Traffic {
    pub tracks: BTreeMap<Key, Track>,
    pub log: VecDeque<Packet>,
    pub selected: Option<Key>,
    pub held: Option<Packet>,
    pub total: u64,
}
impl Traffic {
    pub fn push(&mut self, mut packet: Packet) {
        self.total += 1;
        if let Some(k) = key(&packet) {
            let t = self.tracks.entry(k).or_insert_with(|| Track {
                data: Report::default(),
                latest: packet.clone(),
                count: 0,
                path: VecDeque::new(),
                cpr: [None; 2],
                position_at: None,
            });
            let p = &mut packet.report;
            if let Some(c) = p.cpr {
                let i = c.odd as usize;
                if let Some((at, other)) = t.cpr[1 - i]
                    && packet.at.saturating_duration_since(at).as_secs_f32() <= 10.
                {
                    p.pos = c.resolve(other);
                }
                t.cpr[i] = Some((packet.at, c));
            }
            let d = &mut t.data;
            d.id = p.id;
            if !p.call.is_empty() {
                d.call.clone_from(&p.call)
            }
            if let Some(pos) = p.pos {
                d.pos = Some(pos);
                t.position_at = Some(packet.at);
                if t.path.back() != Some(&pos) {
                    if t.path.len() == 128 {
                        t.path.pop_front();
                    }
                    t.path.push_back(pos);
                }
            }
            d.altitude = p.altitude.or(d.altitude);
            d.speed = p.speed.or(d.speed);
            d.course = p.course.or(d.course);
            d.climb = p.climb.or(d.climb);
            t.count += 1;
            t.latest = packet.clone();
        }
        if self.log.len() == 1024 {
            self.log.pop_back();
        }
        self.log.push_front(packet);
    }
    pub fn expire(&mut self) {
        self.tracks.retain(|_, t| {
            if t.position_at.is_some_and(|at| at.elapsed().as_secs() >= 45) {
                t.data.pos = None;
                t.path.clear();
            }
            t.latest.at.elapsed().as_secs() < 90
        });
        if self.selected.is_some_and(|k| !self.tracks.contains_key(&k)) {
            self.selected = None
        }
    }
    pub fn current(&self) -> Option<&Packet> {
        self.held
            .as_ref()
            .or_else(|| {
                self.selected
                    .and_then(|k| self.tracks.get(&k))
                    .map(|t| &t.latest)
            })
            .or_else(|| self.log.front())
    }
    pub fn select(&mut self, k: Key) {
        self.selected = Some(k);
        self.held = None;
    }
}
