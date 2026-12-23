//! The playlist window, joined to the bottom of the main one.
//!
//! Uses `pledit.bmp` for the frame and `pledit.txt` for list colors. It shows
//! the current track and queue; double-clicking plays a row. Unsupported file
//! controls remain decorative. The panel shares the mini-player window so the
//! two parts stay attached.

use egui::{Color32, Sense};

use crate::api::models::PlayableItem;
use crate::app::{App, NowPlaying};
use crate::i18n::{gettext, pgettext};
use crate::model::{Action, Page, RowContext};
use crate::skin::layout::{self, Area};
use crate::skin::sprites;
use crate::util;

use super::View;

/// One line of the list.
struct Row {
    uri: String,
    label: String,
    /// The title alone, without the number or the artist in front of it, so
    /// a title that reads right to left is placed by its own direction.
    title: String,
    duration_ms: u32,
    /// A line of words between the songs, not a song.
    heading: bool,
    current: bool,
    /// Where the song sits in the queue, when it is queued rather than on.
    queued: Option<usize>,
    /// The pages the MISC menu can open for it.
    album_id: Option<String>,
    artist_id: Option<String>,
}

/// The whole panel, `height` skin pixels tall, drawn into a view whose
/// origin is the panel's top left.
pub(super) fn show(app: &mut App, view: &mut View, now: Option<&NowPlaying>, focused: bool) {
    if app.settings.playlist_shaded {
        shade(app, view, now, focused);
        return;
    }
    let height = app
        .settings
        .playlist_height
        .max(layout::PLAYLIST_MIN_HEIGHT);
    frame(view, height, focused);

    let title = view.interact(
        Area::new(0, 0, layout::WINDOW_WIDTH, layout::PLAYLIST_TITLE_HEIGHT),
        "playlist-title",
        Sense::click_and_drag(),
    );
    if title.drag_started() {
        view.ui
            .ctx()
            .send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if view
        .lamp_button(
            layout::PLAYLIST_CLOSE,
            sprites::PLAYLIST_CLOSE_PRESSED,
            false,
            "playlist-close",
        )
        .clicked()
    {
        app.actions.push(Action::ToggleWinampPlaylist);
    }
    if view
        .lamp_button(
            layout::PLAYLIST_SHADE,
            sprites::PLAYLIST_SHADE_PRESSED,
            false,
            "playlist-shade",
        )
        .clicked()
    {
        app.actions.push(Action::ToggleWinampPlaylistShade);
    }

    search_bar(app, view, height);
    let (mut rows, queue_uris) = rows(app, now);
    // With nothing on and nothing queued, the music files are the list.
    if rows.is_empty() && !app.winamp.finding {
        app.winamp.finding = true;
        app.winamp.reset_playlist_view();
    }
    if app.winamp.finding {
        rows = found_rows(app, now);
        finder_keys(app, view, &rows);
    }
    list(app, view, &rows, height);
    scrollbar(app, view, rows.len(), height);
    grip(app, view, height);
    times(app, view, now, &rows, height);
    mini_transport(app, view, now, height);
    menus(app, view, &rows, &queue_uris, height);
}

/// The little transport in the bottom right: the same as the big one,
/// painted into the skin, so these are only places to click.
fn mini_transport(app: &mut App, view: &mut View, now: Option<&NowPlaying>, height: u32) {
    let (x, dy) = layout::PLAYLIST_MINI_TRANSPORT;
    let y = height - layout::PLAYLIST_BOTTOM_HEIGHT + dy;
    let playing = now.is_some_and(|now| now.playing);
    for (index, name) in ["previous", "play", "pause", "stop", "next", "eject"]
        .into_iter()
        .enumerate()
    {
        let cell = Area::new(x + 10 * index as u32, y, 10, 10);
        let response = view.interact(cell, &format!("playlist-{name}"), Sense::click());
        if !response.clicked() {
            continue;
        }
        match name {
            "previous" => app.actions.push(Action::Previous),
            "play" => app.actions.push(if playing {
                Action::Seek(0)
            } else {
                Action::TogglePlay
            }),
            "pause" if now.is_some() => app.actions.push(Action::TogglePlay),
            "stop" if now.is_some() => {
                if playing {
                    app.actions.push(Action::TogglePlay);
                }
                app.actions.push(Action::Seek(0));
            }
            "next" => app.actions.push(Action::Next),
            "eject" => app.actions.push(Action::ToggleWinampWindow),
            _ => {}
        }
    }
}

/// The playlist rolled up: a bar with the song's name and time, the
/// button to roll it down again, and its X.
fn shade(app: &mut App, view: &mut View, now: Option<&NowPlaying>, focused: bool) {
    use sprites::*;
    let width = layout::WINDOW_WIDTH;
    let height = layout::PLAYLIST_SHADE_HEIGHT;
    view.sprite_at(PLAYLIST_SHADE_LEFT, 0, 0);
    let mut x = 25;
    while x < width - 50 {
        view.sprite_clipped(
            PLAYLIST_SHADE_TILE,
            x,
            0,
            Area::new(25, 0, width - 75, height),
        );
        x += 25;
    }
    let right = if focused {
        PLAYLIST_SHADE_RIGHT_ACTIVE
    } else {
        PLAYLIST_SHADE_RIGHT
    };
    view.sprite_at(right, width - 50, 0);
    let title = view.interact(
        Area::new(0, 0, width, height),
        "playlist-shade-title",
        Sense::click_and_drag(),
    );
    if title.drag_started() {
        view.ui
            .ctx()
            .send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if let Some(now) = now {
        let time = util::format_duration_ms(now.position_ms);
        let time_width = 5 * time.len() as u32;
        let time_x = width - 30 - time_width;
        view.text(&time, Area::new(time_x, 4, time_width, 6));
        let name = label(1, &now.subtitle, &now.title);
        let name_area = Area::new(5, 4, time_x - 5 - 5, 6);
        if name.chars().all(crate::skin::font::covered) {
            view.text(&name, name_area);
        } else {
            super::pixel_line(app, view, &name, name_area);
        }
    }
    if view
        .lamp_button(
            layout::PLAYLIST_SHADE,
            sprites::PLAYLIST_UNSHADE_PRESSED,
            false,
            "playlist-unshade",
        )
        .clicked()
    {
        app.actions.push(Action::ToggleWinampPlaylistShade);
    }
    if view
        .lamp_button(
            layout::PLAYLIST_CLOSE,
            sprites::PLAYLIST_CLOSE_PRESSED,
            false,
            "playlist-shade-close",
        )
        .clicked()
    {
        app.actions.push(Action::ToggleWinampPlaylist);
    }
}

/// The frame: corners and tiles across the top, tiles down the sides
/// however tall the list is, and the two halves of the bottom.
fn frame(view: &mut View, height: u32, focused: bool) {
    use sprites::*;
    let (top_left, title, top_tile, top_right) = if focused {
        (
            PLAYLIST_TOP_LEFT_ACTIVE,
            PLAYLIST_TITLE_ACTIVE,
            PLAYLIST_TOP_TILE_ACTIVE,
            PLAYLIST_TOP_RIGHT_ACTIVE,
        )
    } else {
        (
            PLAYLIST_TOP_LEFT,
            PLAYLIST_TITLE,
            PLAYLIST_TOP_TILE,
            PLAYLIST_TOP_RIGHT,
        )
    };
    // The title sits centred; the tiles either side of it run out to the
    // corners, the last on each side cut to fit, as Winamp cut them.
    let tile = layout::PLAYLIST_TILE_WIDTH;
    let width = layout::WINDOW_WIDTH;
    let inner = width - 2 * tile - 100;
    let left = inner / 2;
    let right = inner - left;
    view.sprite_at(top_left, 0, 0);
    let left_run = Area::new(tile, 0, left, layout::PLAYLIST_TITLE_HEIGHT);
    let mut x = tile;
    while x < tile + left {
        view.sprite_clipped(top_tile, x, 0, left_run);
        x += tile;
    }
    view.sprite_at(title, tile + left, 0);
    let right_run = Area::new(tile + left + 100, 0, right, layout::PLAYLIST_TITLE_HEIGHT);
    let mut x = tile + left + 100;
    while x < width - tile {
        view.sprite_clipped(top_tile, x, 0, right_run);
        x += tile;
    }
    view.sprite_at(top_right, width - tile, 0);

    let middle = Area::new(
        0,
        layout::PLAYLIST_TITLE_HEIGHT,
        layout::WINDOW_WIDTH,
        height - layout::PLAYLIST_TITLE_HEIGHT - layout::PLAYLIST_BOTTOM_HEIGHT,
    );
    let mut y = middle.y;
    while y < middle.y + middle.height {
        view.sprite_clipped(PLAYLIST_LEFT_TILE, 0, y, middle);
        view.sprite_clipped(
            PLAYLIST_RIGHT_TILE,
            layout::WINDOW_WIDTH - layout::PLAYLIST_RIGHT_WIDTH,
            y,
            middle,
        );
        y += layout::PLAYLIST_TILE_HEIGHT;
    }
    let bottom = height - layout::PLAYLIST_BOTTOM_HEIGHT;
    view.sprite_at(PLAYLIST_BOTTOM_LEFT, 0, bottom);
    view.sprite_at(PLAYLIST_BOTTOM_RIGHT, 125, bottom);
}

/// The list's own area, between the tiles.
fn list_area(height: u32) -> Area {
    Area::new(
        layout::PLAYLIST_LEFT_WIDTH,
        layout::PLAYLIST_TITLE_HEIGHT + SEARCH_HEIGHT,
        layout::WINDOW_WIDTH - layout::PLAYLIST_LEFT_WIDTH - layout::PLAYLIST_RIGHT_WIDTH,
        height - layout::PLAYLIST_TITLE_HEIGHT - layout::PLAYLIST_BOTTOM_HEIGHT - SEARCH_HEIGHT,
    )
}

fn rows_visible(height: u32) -> usize {
    (list_area(height).height / layout::PLAYLIST_TRACK_HEIGHT) as usize
}

/// The search bar above the songs, in skin pixels.
const SEARCH_HEIGHT: u32 = 15;
/// The strip at the right of a found song that queues it.
const ADD_WIDTH: u32 = 13;

/// The search field at the top of the list. Clicking it turns the list to
/// the folder's songs, and typing searches them and Spotify together.
fn search_bar(app: &mut App, view: &mut View, height: u32) {
    let locale = app.locale;
    let unit = view.unit;
    let rgb = |color: [u8; 3]| Color32::from_rgb(color[0], color[1], color[2]);
    let normal = rgb(view.skin.playlist.normal);
    let lit = rgb(view.skin.playlist.current);
    let songs = list_area(height);
    let bar = Area::new(
        songs.x,
        layout::PLAYLIST_TITLE_HEIGHT,
        songs.width,
        SEARCH_HEIGHT,
    );
    view.fill(
        bar.x,
        bar.y,
        bar.width,
        bar.height,
        rgb(view.skin.playlist.normal_background),
    );
    let finding = app.winamp.finding;
    view.fill(
        bar.x,
        bar.y + bar.height - 1,
        bar.width,
        1,
        if finding {
            lit
        } else {
            normal.gamma_multiply(0.35)
        },
    );
    // A magnifying glass.
    let painter = view.ui.painter().clone();
    let glass = view.rect(Area::new(bar.x + 4, bar.y + 3, 6, 6));
    let stroke = egui::Stroke::new(unit, if finding { lit } else { normal });
    painter.circle_stroke(glass.center(), 2.5 * unit, stroke);
    painter.line_segment(
        [
            glass.center() + egui::vec2(1.9, 1.9) * unit,
            glass.center() + egui::vec2(4.6, 4.6) * unit,
        ],
        stroke,
    );
    let close = finding.then(|| {
        let area = Area::new(bar.x + bar.width - 14, bar.y, 14, SEARCH_HEIGHT - 1);
        let response = view
            .interact(area, "finder-close", Sense::click())
            .on_hover_text(gettext(locale, "Back to the queue").as_ref());
        let middle = view.rect(area).center();
        let color = if response.hovered() { lit } else { normal };
        for side in [-1.0, 1.0] {
            painter.line_segment(
                [
                    middle + egui::vec2(-2.5, -2.5 * side) * unit,
                    middle + egui::vec2(2.5, 2.5 * side) * unit,
                ],
                egui::Stroke::new(unit, color),
            );
        }
        response.clicked()
    });

    let id = egui::Id::unique("winamp-search");
    let field = view.rect(Area::new(
        bar.x + 14,
        bar.y,
        bar.width - 28,
        SEARCH_HEIGHT - 1,
    ));
    let font = egui::FontId::proportional((6.5 * unit).clamp(9.0, 26.0));
    let before = app.search.query.clone();
    let hint = if app.is_connected() {
        gettext(locale, "Search my music and Spotify")
    } else {
        gettext(locale, "Search my music")
    };
    let response = view
        .ui
        .scope(|ui| {
            ui.visuals_mut().text_cursor.stroke = egui::Stroke::new(unit, lit);
            ui.visuals_mut().selection.bg_fill = rgb(view.skin.playlist.selected_background);
            ui.put(
                field,
                egui::TextEdit::singleline(&mut app.search.query)
                    .id(id)
                    .frame(egui::Frame::NONE)
                    .margin(egui::Margin::ZERO)
                    .align(egui::Align2::LEFT_CENTER)
                    .font(font.clone())
                    .text_color(lit)
                    .hint_text(
                        egui::RichText::new(hint)
                            .font(font)
                            .color(normal.gamma_multiply(0.6)),
                    )
                    .desired_width(field.width()),
            )
        })
        .inner;
    if std::mem::take(&mut app.winamp.finder_focus) {
        response.request_focus();
    }
    if response.gained_focus() && !app.winamp.finding {
        app.winamp.finding = true;
        app.winamp.reset_playlist_view();
    }
    if app.search.query != before {
        if app.search.query.is_empty() {
            app.actions.push(Action::EndSearchRun);
        }
        if app.is_connected() {
            app.search.typed_at = Some(std::time::Instant::now());
        }
        app.winamp.reset_playlist_view();
    }
    if close == Some(true) {
        response.surrender_focus();
        app.close_finder();
    }
}

/// Up and Down pick a found song, Enter plays it, Escape goes back.
fn finder_keys(app: &mut App, view: &View, rows: &[Row]) {
    let ctx = view.ui.ctx().clone();
    let id = egui::Id::unique("winamp-search");
    let (up, down, enter, escape) = ctx.input(|input| {
        let pressed = |key| input.key_pressed(key);
        (
            pressed(egui::Key::ArrowUp),
            pressed(egui::Key::ArrowDown),
            pressed(egui::Key::Enter),
            pressed(egui::Key::Escape),
        )
    });
    if egui::Popup::is_any_open(&ctx) || ctx.input(|input| input.modifiers.any()) {
        return;
    }
    if escape {
        ctx.memory_mut(|memory| memory.surrender_focus(id));
        app.close_finder();
        return;
    }
    let songs: Vec<usize> = (0..rows.len())
        .filter(|index| !rows[*index].heading)
        .collect();
    let picked = app.winamp.playlist_selection.iter().min().copied();
    let place = picked.and_then(|row| songs.iter().position(|index| *index == row));
    if (up || down) && !songs.is_empty() {
        let next = match place {
            None => 0,
            Some(place) if down => (place + 1).min(songs.len() - 1),
            Some(place) => place.saturating_sub(1),
        };
        app.winamp.playlist_selection.clear();
        app.winamp.playlist_selection.insert(songs[next]);
        let visible = rows_visible(
            app.settings
                .playlist_height
                .max(layout::PLAYLIST_MIN_HEIGHT),
        );
        let first = app.winamp.playlist_scroll;
        if songs[next] < first {
            app.winamp.playlist_scroll = songs[next];
        } else if songs[next] >= first + visible {
            app.winamp.playlist_scroll = songs[next] + 1 - visible;
        }
    }
    if enter {
        if let Some(row) = place.or(Some(0)).and_then(|place| songs.get(place)) {
            play_found(app, rows, *row);
        } else if !app.search.query.trim().is_empty() {
            // Enter before the results arrived: play the best match.
            app.actions.push(Action::PlaySearch {
                kind: "track".into(),
                query: app.search.query.trim().to_string(),
            });
        }
    }
}

/// A music file starts the listed files from there, in NullWave's own player. One
/// from Spotify plays on its own, and Spotify follows it with its like.
fn play_found(app: &mut App, rows: &[Row], index: usize) {
    let row = &rows[index];
    let local = |row: &&Row| crate::deck::is_file_uri(&row.uri);
    if !local(&row) {
        app.actions.push(Action::PlayUris {
            uris: vec![row.uri.clone()],
            index: 0,
        });
        return;
    }
    let uris = rows
        .iter()
        .filter(local)
        .map(|row| row.uri.clone())
        .collect();
    let before = rows[..index].iter().filter(local).count();
    app.actions.push(Action::PlayUris {
        uris,
        index: before as u32,
    });
}

/// The music files that match what is typed, then Spotify's songs.
fn found_rows(app: &App, now: Option<&NowPlaying>) -> Vec<Row> {
    let locale = app.locale;
    let heading = |text: String| Row {
        uri: String::new(),
        title: text.clone(),
        label: text,
        duration_ms: 0,
        heading: true,
        current: false,
        queued: None,
        album_id: None,
        artist_id: None,
    };
    let song = |number: usize, item: &PlayableItem| {
        let (album_id, artist_id) = ids(item);
        Row {
            uri: item.uri().to_string(),
            label: label(number, &item.subtitle(), item.name()),
            title: item.name().to_string(),
            duration_ms: item.duration_ms(),
            heading: false,
            current: now.is_some_and(|now| now.uri == item.uri()),
            queued: None,
            album_id,
            artist_id,
        }
    };
    let query = app.search.query.trim().to_lowercase();
    let mut rows = Vec::new();
    let library = &app.deck.library;
    let found: Vec<_> = library
        .songs
        .iter()
        .filter(|song| song.matches(&query))
        .collect();
    let has_folders = !app.settings.music_folders.is_empty();
    if has_folders && (query.is_empty() || !found.is_empty()) {
        let mut text = match library.reading {
            Some(read) => {
                gettext(locale, "Reading your music… {count}").replace("{count}", &read.to_string())
            }
            None => format!("{} ({})", gettext(locale, "My music"), found.len()),
        };
        if query.is_empty() && library.unplayable > 0 && library.reading.is_none() {
            text += &gettext(locale, ", {count} files can't play")
                .replace("{count}", &library.unplayable.to_string());
        }
        rows.push(heading(text));
        if query.is_empty() {
            rows.extend(library.missing.iter().map(|folder| {
                heading(
                    gettext(locale, "Not connected: {folder}")
                        .replace("{folder}", &folder.display().to_string()),
                )
            }));
        }
        rows.extend(found.iter().enumerate().map(|(index, song)| Row {
            uri: song.uri(),
            label: label(index + 1, &song.artist, &song.title),
            title: song.title.clone(),
            duration_ms: song.duration_ms,
            heading: false,
            current: app.deck.current().is_some_and(|on| on.path == song.path),
            queued: None,
            album_id: None,
            artist_id: None,
        }));
    } else if query.is_empty() {
        for line in [
            "Drop a music folder here to play your songs,",
            "or click ADD and choose Add music folder.",
        ] {
            rows.push(heading(gettext(locale, line).into_owned()));
        }
    }
    if query.is_empty() {
        return rows;
    }
    // Without a sign-in only the music files are searched.
    if !app.is_connected() {
        if found.is_empty() {
            rows.push(heading(
                gettext(locale, "Nothing found in your music.").into_owned(),
            ));
        }
        return rows;
    }
    // Results of an older query wait out of sight while a new one is typed.
    let settled = app.search.typed_at.is_none()
        && app.search.committed.to_lowercase() == query
        && !app.search.catalogue_pending;
    let tracks = app
        .search
        .results
        .get()
        .filter(|_| settled)
        .and_then(|results| results.tracks.as_ref());
    match tracks {
        Some(tracks) if !tracks.items.is_empty() => {
            rows.push(heading("Spotify".into()));
            rows.extend(
                tracks
                    .items
                    .iter()
                    .enumerate()
                    .map(|(index, track)| song(index + 1, &PlayableItem::Track(track.clone()))),
            );
        }
        _ if !settled => rows.push(heading(gettext(locale, "Searching Spotify…").into_owned())),
        _ => rows.push(heading(match &app.search.error {
            Some(error) => error.clone(),
            None => gettext(locale, "Nothing found on Spotify.").into_owned(),
        })),
    }
    rows
}

/// The album and artist pages of a song.
fn ids(item: &PlayableItem) -> (Option<String>, Option<String>) {
    match item {
        PlayableItem::Track(track) => (
            track
                .album
                .as_ref()
                .map(|album| album.id.clone())
                .filter(|id| !id.is_empty()),
            track.artists.first().and_then(|artist| artist.id.clone()),
        ),
        _ => (None, None),
    }
}

/// What is playing, then the queue, numbered the way Winamp numbered a
/// playlist. The queue's URIs come along for playing from a row.
fn rows(app: &App, now: Option<&NowPlaying>) -> (Vec<Row>, Vec<String>) {
    if let Some(on) = app.deck.current() {
        let row = |number: usize, song: &crate::deck::Song| Row {
            uri: song.uri(),
            label: label(number, &song.artist, &song.title),
            title: song.title.clone(),
            duration_ms: song.duration_ms,
            heading: false,
            current: number == 1,
            queued: number.checked_sub(2),
            album_id: None,
            artist_id: None,
        };
        let songs = std::iter::once(on).chain(app.deck.upcoming());
        let rows = songs
            .enumerate()
            .map(|(index, song)| row(index + 1, song))
            .collect();
        // Spotify cannot keep a playlist of files.
        return (rows, Vec::new());
    }
    let queue = app.queue.get();
    let mut rows = Vec::new();
    // The queue arrives over the Web API and lags a double-click by a
    // round trip; what the player says is on right now wins, and a queued
    // copy of that song is left out until the fetched queue catches up.
    let current = queue
        .and_then(|queue| queue.currently_playing.as_ref())
        .filter(|item| now.is_none_or(|now| now.uri == item.uri()));
    if let Some(item) = current {
        let (album_id, artist_id) = ids(item);
        rows.push(Row {
            uri: item.uri().to_string(),
            label: label(1, &item.subtitle(), item.name()),
            title: item.name().to_string(),
            duration_ms: item.duration_ms(),
            heading: false,
            current: true,
            queued: None,
            album_id,
            artist_id,
        });
    } else if let Some(now) = now {
        rows.push(Row {
            uri: now.uri.clone(),
            label: label(1, &now.subtitle, &now.title),
            title: now.title.clone(),
            duration_ms: now.duration_ms,
            heading: false,
            current: true,
            queued: None,
            album_id: now.album_id.clone(),
            artist_id: now.artists.first().and_then(|artist| artist.id.clone()),
        });
    }
    let queued: &[PlayableItem] = queue.map(|queue| queue.queue.as_slice()).unwrap_or(&[]);
    let stale = current.is_none() && queue.is_some();
    let mut skipped_playing = false;
    for (index, item) in queued.iter().enumerate() {
        if stale && !skipped_playing && now.is_some_and(|now| now.uri == item.uri()) {
            skipped_playing = true;
            continue;
        }
        let (album_id, artist_id) = ids(item);
        rows.push(Row {
            uri: item.uri().to_string(),
            label: label(rows.len() + 1, &item.subtitle(), item.name()),
            title: item.name().to_string(),
            duration_ms: item.duration_ms(),
            heading: false,
            current: false,
            queued: Some(index),
            album_id,
            artist_id,
        });
    }
    let uris = queued.iter().map(|item| item.uri().to_string()).collect();
    (rows, uris)
}

fn label(number: usize, subtitle: &str, title: &str) -> String {
    if subtitle.is_empty() {
        format!("{number}. {title}")
    } else {
        format!("{number}. {subtitle} - {title}")
    }
}

/// The rows, in the skin's colours and a font the size Winamp's was.
fn list(app: &mut App, view: &mut View, rows: &[Row], height: u32) {
    let style = view.skin.playlist.clone();
    let rgb = |color: [u8; 3]| Color32::from_rgb(color[0], color[1], color[2]);
    let area = list_area(height);
    view.fill(
        area.x,
        area.y,
        area.width,
        area.height,
        rgb(style.normal_background),
    );

    let visible = rows_visible(height);
    let most = rows.len().saturating_sub(visible);
    // The wheel, over the list.
    // `contains_pointer`, not `hovered`: the rows drawn on top of the list
    // would take the hover and the wheel with it.
    let hovered = view
        .interact(area, "playlist-list", Sense::hover())
        .contains_pointer();
    if hovered {
        let row_points = layout::PLAYLIST_TRACK_HEIGHT as f32 * view.unit;
        let (lines, points, pages) = view.ui.ctx().input(|input| {
            input
                .events
                .iter()
                .fold((0.0, 0.0, 0.0), |sum, event| match event {
                    egui::Event::MouseWheel { unit, delta, .. } => match unit {
                        // One detent is one event however many lines the
                        // system says it is worth; a free-spinning wheel's
                        // fractions still add up.
                        egui::MouseWheelUnit::Line => {
                            let notch = if delta.y.abs() >= 1.0 {
                                delta.y.signum()
                            } else {
                                delta.y
                            };
                            (sum.0 + notch, sum.1, sum.2)
                        }
                        egui::MouseWheelUnit::Point => (sum.0, sum.1 + delta.y, sum.2),
                        egui::MouseWheelUnit::Page => (sum.0, sum.1, sum.2 + delta.y),
                    },
                    _ => sum,
                })
        });
        app.winamp.playlist_wheel += rows_for_wheel(lines, points, pages, row_points, visible);
        let rows_moved = app.winamp.playlist_wheel.trunc();
        if rows_moved != 0.0 {
            app.winamp.playlist_wheel -= rows_moved;
            let scroll = app.winamp.playlist_scroll as i64 + rows_moved as i64;
            app.winamp.playlist_scroll = scroll.clamp(0, most as i64) as usize;
        }
    }
    app.winamp.playlist_scroll = app.winamp.playlist_scroll.min(most);
    let scroll = app.winamp.playlist_scroll;
    let autoscroll_rect = view.rect(area);
    crate::autoscroll::playlist(
        view.ui,
        autoscroll_rect,
        scroll,
        most,
        layout::PLAYLIST_TRACK_HEIGHT as f32 * view.unit,
    );

    let ctx = view.ui.ctx().clone();
    let clip = view.rect(area).intersect(view.ui.clip_rect());
    let painter = view.ui.painter().with_clip_rect(clip);
    let pad = 3;
    for (offset, row) in rows.iter().skip(scroll).take(visible).enumerate() {
        if row.heading {
            let line = Area::new(
                area.x + pad,
                area.y + offset as u32 * layout::PLAYLIST_TRACK_HEIGHT,
                area.width - 2 * pad,
                layout::PLAYLIST_TRACK_HEIGHT,
            );
            let words = app
                .winamp
                .playlist_text
                .fitted(&row.label, line.width as f32);
            let drawn = app.winamp.playlist_text.line(&ctx, &words);
            let at = Area::new(
                line.x,
                line.y + (line.height.saturating_sub(drawn.height)) / 2,
                drawn.width.min(line.width),
                drawn.height,
            );
            painter.image(
                drawn.texture.id(),
                view.rect(at),
                egui::Rect::from_min_max(
                    egui::pos2(0.0, 0.0),
                    egui::pos2(at.width as f32 / drawn.width.max(1) as f32, 1.0),
                ),
                rgb(style.normal).gamma_multiply(0.6),
            );
            continue;
        }
        let line = Area::new(
            area.x,
            area.y + offset as u32 * layout::PLAYLIST_TRACK_HEIGHT,
            area.width - if app.winamp.finding { ADD_WIDTH } else { 0 },
            layout::PLAYLIST_TRACK_HEIGHT,
        );
        if app.winamp.finding {
            let area = Area::new(line.x + line.width, line.y, ADD_WIDTH, line.height);
            let id = format!("finder-add-{}", scroll + offset);
            let can_queue = app.can_queue(&row.uri);
            let response = view
                .interact(area, &id, Sense::click())
                .on_hover_text(gettext(app.locale, "Add to queue").as_ref());
            let added = app.winamp.finder_added.contains(&row.uri);
            let middle = view.rect(area).center();
            let color = match (can_queue, added || response.hovered()) {
                (false, _) => rgb(style.normal).gamma_multiply(0.3),
                (_, true) => rgb(style.current),
                _ => rgb(style.normal),
            };
            let stroke = egui::Stroke::new(view.unit, color);
            let at = |x: f32, y: f32| middle + egui::vec2(x, y) * view.unit;
            if added {
                painter.line_segment([at(-3.0, 0.0), at(-1.0, 2.5)], stroke);
                painter.line_segment([at(-1.0, 2.5), at(3.0, -2.5)], stroke);
            } else {
                painter.line_segment([at(-3.0, 0.0), at(3.0, 0.0)], stroke);
                painter.line_segment([at(0.0, -3.0), at(0.0, 3.0)], stroke);
            }
            if response.clicked() && can_queue {
                app.winamp.finder_added.insert(row.uri.clone());
                app.actions.push(Action::AddToQueue {
                    uri: row.uri.clone(),
                    label: row.title.clone(),
                });
            }
        }
        let rect = view.rect(line);
        let response = view.ui.interact(
            rect,
            egui::Id::unique(("playlist-row", scroll + offset)),
            Sense::click(),
        );
        crate::autoscroll::row(view.ui, &response);
        if response.clicked() {
            let adding = view.ui.ctx().input(|input| input.modifiers.command);
            // Selection is by row, not by song: the same song can sit in
            // the list more than once and one click means one row.
            let index = scroll + offset;
            let selection = &mut app.winamp.playlist_selection;
            if adding {
                if !selection.remove(&index) {
                    selection.insert(index);
                }
            } else {
                selection.clear();
                selection.insert(index);
            }
        }
        if response.double_clicked() && app.winamp.finding {
            play_found(app, rows, scroll + offset);
        }
        if response.double_clicked()
            && let Some(index) = row.queued
        {
            app.actions.push(Action::PlayFromRow {
                context: RowContext::Queue,
                uri: row.uri.clone(),
                index: index as u32,
            });
        }
        if app.winamp.playlist_selection.contains(&(scroll + offset)) {
            painter.rect_filled(rect, 0.0, rgb(style.selected_background));
        }
        let color = rgb(if row.current {
            style.current
        } else {
            style.normal
        });
        let text = &mut app.winamp.playlist_text;
        let duration = util::format_duration_ms(row.duration_ms);
        let duration_width = text.width(&duration).ceil() as u32;
        let title_room = line.width.saturating_sub(3 * pad + duration_width);
        let title = text.fitted(&row.label, title_room as f32);
        let duration_line = text.line(&ctx, &duration);
        let duration_at = Area::new(
            line.x + line.width - pad - duration_line.width,
            line.y + (line.height.saturating_sub(duration_line.height)) / 2,
            duration_line.width,
            duration_line.height,
        );
        painter.image(
            duration_line.texture.id(),
            view.rect(duration_at),
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            color,
        );
        let title_line = text.line(&ctx, &title);
        // A title that reads right to left hugs the right edge of its room,
        // the way every other view places one, rather than starting at the
        // left and leaving the gap a left-to-right title fills. The row's
        // direction is the title's own: the number and a Latin artist in
        // front of an Arabic or Hebrew title must not place it on the left.
        let title_at = Area::new(
            title_x(line.x, pad, title_room, title_line.width, &row.title),
            line.y + (line.height.saturating_sub(title_line.height)) / 2,
            title_line.width.min(title_room),
            title_line.height,
        );
        let uv_right = title_at.width as f32 / title_line.width.max(1) as f32;
        painter.image(
            title_line.texture.id(),
            view.rect(title_at),
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(uv_right, 1.0)),
            color,
        );
    }
}

/// How many rows a frame's wheel moves the list, positive downwards. A
/// notch scrolls three rows, the Windows default Winamp's list followed;
/// a trackpad's points scroll a row per row's height; a page is the rows
/// in view. egui's deltas are positive when the content moves down, which
/// is scrolling up.
fn rows_for_wheel(lines: f32, points: f32, pages: f32, row_points: f32, visible: usize) -> f32 {
    -(lines * 3.0 + points / row_points + pages * visible as f32)
}

/// Where a row's title starts: against the right edge of its room when the
/// title reads right to left, at the left otherwise. The number and the
/// artist in front of the title do not decide this; the title does.
fn title_x(x: u32, pad: u32, room: u32, drawn: u32, title: &str) -> u32 {
    if crate::bidi::is_rtl(title) {
        x + pad + room - drawn.min(room)
    } else {
        x + pad
    }
}

/// The handle in the right-hand tiles, dragged to scroll.
fn scrollbar(app: &mut App, view: &mut View, rows: usize, height: u32) {
    let visible = rows_visible(height);
    let most = rows.saturating_sub(visible);
    let top = layout::PLAYLIST_TITLE_HEIGHT;
    let travel = height
        .saturating_sub(layout::PLAYLIST_TITLE_HEIGHT + layout::PLAYLIST_BOTTOM_HEIGHT)
        .saturating_sub(layout::PLAYLIST_SCROLL_HANDLE_HEIGHT);
    let fraction = if most == 0 {
        0.0
    } else {
        app.winamp.playlist_scroll as f32 / most as f32
    };
    let y = top + (fraction * travel as f32).round() as u32;
    let handle = Area::new(
        layout::PLAYLIST_SCROLL_X,
        y,
        8,
        layout::PLAYLIST_SCROLL_HANDLE_HEIGHT,
    );
    let response = view.interact(handle, "playlist-scroll", Sense::click_and_drag());
    if response.dragged()
        && most > 0
        && let Some(pos) = response.interact_pointer_pos()
    {
        let pointer = (pos.y - view.origin.y) / view.unit
            - top as f32
            - layout::PLAYLIST_SCROLL_HANDLE_HEIGHT as f32 / 2.0;
        let fraction = (pointer / travel as f32).clamp(0.0, 1.0);
        app.winamp.playlist_scroll = (fraction * most as f32).round() as usize;
    }
    let sprite = if response.dragged() || response.is_pointer_button_down_on() {
        sprites::PLAYLIST_SCROLL_HANDLE_PRESSED
    } else {
        sprites::PLAYLIST_SCROLL_HANDLE
    };
    view.sprite(sprite, handle);
}

/// The corner that stretches the list, a tile row at a time.
fn grip(app: &mut App, view: &mut View, height: u32) {
    let corner = Area::new(
        layout::WINDOW_WIDTH - layout::PLAYLIST_GRIP,
        height - layout::PLAYLIST_GRIP,
        layout::PLAYLIST_GRIP,
        layout::PLAYLIST_GRIP,
    );
    let response = view
        .interact(corner, "playlist-grip", Sense::drag())
        .on_hover_cursor(egui::CursorIcon::ResizeVertical);
    if response.dragged() {
        app.winamp.playlist_resize += response.drag_delta().y / view.unit;
        let step = layout::PLAYLIST_RESIZE_STEP as f32;
        let steps = (app.winamp.playlist_resize / step).trunc();
        if steps != 0.0 {
            app.winamp.playlist_resize -= steps * step;
            let wanted = (height as i64 + steps as i64 * step as i64).clamp(
                layout::PLAYLIST_MIN_HEIGHT as i64,
                layout::PLAYLIST_MAX_HEIGHT as i64,
            ) as u32;
            if wanted != height {
                app.actions.push(Action::SetPlaylistHeight(wanted));
            }
        }
    }
    if response.drag_stopped() {
        app.winamp.playlist_resize = 0.0;
    }
}

/// The selected songs' time over the queue's total, as Winamp's list
/// showed them, and the song's own time where Winamp kept it, in the
/// skin's small font.
fn times(app: &App, view: &mut View, now: Option<&NowPlaying>, rows: &[Row], height: u32) {
    let bottom = height - layout::PLAYLIST_BOTTOM_HEIGHT;
    let total: u32 = rows.iter().map(|row| row.duration_ms).sum();
    let selected: u32 = rows
        .iter()
        .enumerate()
        .filter(|(index, _)| app.winamp.playlist_selection.contains(index))
        .map(|(_, row)| row.duration_ms)
        .sum();
    let running = format!(
        "{}/{}",
        util::format_duration_ms(selected),
        util::format_duration_ms(total)
    );
    let (x, dy) = layout::PLAYLIST_RUNNING_TIME;
    view.text(
        &running,
        Area::new(x, bottom + dy, 5 * running.len() as u32, 6),
    );
    if let Some(now) = now {
        let (x, dy) = layout::PLAYLIST_TRACK_TIME;
        let elapsed = util::format_duration_ms(now.position_ms);
        view.text(
            &elapsed,
            Area::new(x, bottom + dy, 5 * elapsed.len() as u32, 6),
        );
    }
}

/// Bottom menus adapted to supported Spotify actions.
fn menus(app: &mut App, view: &mut View, rows: &[Row], queue_uris: &[String], height: u32) {
    let bottom = height - layout::PLAYLIST_BOTTOM_HEIGHT;
    let unit = view.unit;
    for (name, x) in layout::PLAYLIST_MENUS {
        let area = Area::new(x, bottom + 8, 22, 18);
        let button = view.interact(area, &format!("playlist-menu-{name}"), Sense::click());
        super::menu(
            egui::Popup::menu(&button),
            view.skin,
            unit,
            |ui| match name {
                "add" => add_menu(app, ui),
                "rem" => rem_menu(app, ui, rows),
                "sel" => sel_menu(app, ui, rows),
                "misc" => misc_menu(app, ui, rows),
                _ => list_menu(app, ui, rows, queue_uris),
            },
        );
    }
}

/// Where a song comes from here: the search above the list, a folder on this
/// computer, or Liked Songs.
fn add_menu(app: &mut App, ui: &mut egui::Ui) {
    let locale = app.locale;
    if ui.button(gettext(locale, "Search").as_ref()).clicked() {
        app.open_finder();
    }
    if ui.button(gettext(locale, "My music").as_ref()).clicked() {
        app.show_music();
    }
    if ui
        .button(gettext(locale, "Add music folder").as_ref())
        .clicked()
    {
        app.actions.push(Action::ChooseMusicFolders);
    }
    if !app.settings.music_folders.is_empty() {
        ui.menu_button(gettext(locale, "Remove folder").as_ref(), |ui| {
            for folder in &app.settings.music_folders {
                let name = std::path::Path::new(folder).file_name().map_or_else(
                    || folder.clone(),
                    |name| name.to_string_lossy().into_owned(),
                );
                if ui.button(name).on_hover_text(folder).clicked() {
                    app.actions.push(Action::ForgetMusicFolder(folder.clone()));
                    ui.close();
                }
            }
        });
    }
    if ui.button(gettext(locale, "Liked Songs").as_ref()).clicked() {
        app.actions.push(Action::Open(Page::LikedSongs));
        app.actions.push(Action::ToggleWinampWindow);
    }
}

fn rem_menu(app: &mut App, ui: &mut egui::Ui, rows: &[Row]) {
    let locale = app.locale;
    // Selection is by list row; only the songs the user queued can go.
    let removable: Vec<(usize, String)> = rows
        .iter()
        .enumerate()
        .filter(|(row, _)| app.winamp.playlist_selection.contains(row))
        .filter_map(|(_, row)| row.queued.map(|index| (index, row.uri.clone())))
        .filter(|(index, _)| app.can_remove_from_queue(*index))
        .collect();
    let mut remove = ui.add_enabled(
        !removable.is_empty(),
        egui::Button::new(gettext(locale, "Remove selected").as_ref()),
    );
    if !app.queue_locally_reorderable() {
        remove = remove.on_disabled_hover_text(
            gettext(locale, "You can only change this computer's queue.").as_ref(),
        );
    }
    if remove.clicked() {
        // The rows below move up, so the selection's indexes would name
        // other songs.
        app.winamp.playlist_selection.clear();
        app.actions
            .push(Action::RemoveFromQueue { rows: removable });
    }
    if ui
        .add_enabled(
            app.can_clear_queue(),
            egui::Button::new(gettext(locale, "Remove all").as_ref()),
        )
        .on_disabled_hover_text(
            gettext(locale, "You can only clear this computer's queue.").as_ref(),
        )
        .clicked()
    {
        app.actions.push(Action::ClearQueue);
    }
}

fn sel_menu(app: &mut App, ui: &mut egui::Ui, rows: &[Row]) {
    let locale = app.locale;
    let songs: Vec<usize> = (0..rows.len())
        .filter(|index| !rows[*index].heading)
        .collect();
    // Translators: Selects every song in the list.
    let all = pgettext(locale, "selection", "All");
    // Translators: Clears the selection of songs in the list.
    let none = pgettext(locale, "selection", "None");
    // Translators: Selects the songs that are not selected, and clears the rest.
    let invert = pgettext(locale, "selection", "Invert");
    let selection = &mut app.winamp.playlist_selection;
    if ui.button(all.as_ref()).clicked() {
        selection.extend(songs.iter().copied());
    }
    if ui.button(none.as_ref()).clicked() {
        selection.clear();
    }
    if ui.button(invert.as_ref()).clicked() {
        for index in songs {
            if !selection.remove(&index) {
                selection.insert(index);
            }
        }
    }
}

/// The pages of the selected song, or of the one playing.
fn misc_menu(app: &mut App, ui: &mut egui::Ui, rows: &[Row]) {
    let locale = app.locale;
    let chosen = rows
        .iter()
        .enumerate()
        .find(|(index, _)| app.winamp.playlist_selection.contains(index))
        .map(|(_, row)| row)
        .or_else(|| rows.iter().find(|row| row.current));
    let Some(row) = chosen else {
        ui.add_enabled(
            false,
            egui::Button::new(gettext(locale, "Song info").as_ref()),
        );
        return;
    };
    if let Some(album) = &row.album_id
        && ui.button(gettext(locale, "Song info").as_ref()).clicked()
    {
        app.actions.push(Action::Open(Page::Album(album.clone())));
        app.actions.push(Action::ToggleWinampWindow);
    }
    if let Some(artist) = &row.artist_id
        && ui.button(gettext(locale, "Artist").as_ref()).clicked()
    {
        app.actions.push(Action::Open(Page::Artist(artist.clone())));
        app.actions.push(Action::ToggleWinampWindow);
    }
}

/// Your playlists to play, and the queue kept as a new one.
fn list_menu(app: &mut App, ui: &mut egui::Ui, rows: &[Row], queue_uris: &[String]) {
    let playlists: Vec<(String, String)> = app
        .library
        .playlists
        .get()
        .map(|playlists| {
            playlists
                .iter()
                .map(|playlist| (playlist.name.clone(), playlist.uri.clone()))
                .collect()
        })
        .unwrap_or_default();
    let locale = app.locale;
    ui.menu_button(gettext(locale, "Load list").as_ref(), |ui| {
        crate::autoscroll::show(
            ui,
            // egui's own salt for a scroll area that names none.
            "scroll_area",
            egui::ScrollArea::vertical().max_height(super::menu_limit(ui)),
            egui::Vec2b::new(false, true),
            |ui| {
                if playlists.is_empty() {
                    ui.add_enabled(
                        false,
                        egui::Button::new(gettext(locale, "No playlists yet").as_ref()),
                    );
                }
                for (name, uri) in &playlists {
                    if ui.button(name).clicked() {
                        app.actions.push(Action::PlayContext {
                            uri: uri.clone(),
                            offset_uri: None,
                            offset_index: None,
                        });
                        ui.close();
                    }
                }
            },
        );
    });
    let saveable =
        !app.deck.active() && (!queue_uris.is_empty() || rows.iter().any(|row| row.current));
    if ui
        .add_enabled(
            saveable,
            egui::Button::new(gettext(locale, "Save list").as_ref()),
        )
        .on_hover_text(gettext(locale, "Save the queue as a new playlist").as_ref())
        .clicked()
    {
        let mut uris: Vec<String> = rows
            .iter()
            .filter(|row| row.current)
            .map(|row| row.uri.clone())
            .collect();
        uris.extend(queue_uris.iter().cloned());
        app.actions.push(Action::CreatePlaylist {
            name: app.queue_playlist_name(),
            public: false,
            add_uris: uris,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_numbered_the_way_winamp_did() {
        assert_eq!(label(1, "Bonobo", "Rosewood"), "1. Bonobo - Rosewood");
        assert_eq!(label(12, "", "Episode 12"), "12. Episode 12");
    }

    #[test]
    fn a_notch_scrolls_three_rows_as_windows_did() {
        assert_eq!(rows_for_wheel(-1.0, 0.0, 0.0, 20.0, 8), 3.0);
        assert_eq!(rows_for_wheel(2.0, 0.0, 0.0, 20.0, 8), -6.0);
        assert_eq!(rows_for_wheel(0.0, -40.0, 0.0, 20.0, 8), 2.0);
        assert_eq!(rows_for_wheel(0.0, 0.0, -1.0, 20.0, 8), 8.0);
    }

    #[test]
    fn the_list_holds_whole_rows_only() {
        assert_eq!(rows_visible(116), 3);
        assert_eq!(rows_visible(174), 7);
        assert_eq!(list_area(174), Area::new(12, 35, 243, 101));
    }

    /// Signed out and without Spotify, the music files are listed, searched,
    /// played, skipped, queued and turned down.
    #[test]
    fn music_files_play_without_spotify() {
        let ctx = egui::Context::default();
        let root = std::env::temp_dir().join(format!("nullwave-files-{}", std::process::id()));
        let mut app = App::new(
            &crate::backend::Waker::default(),
            crate::paths::AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            crate::settings::Settings::default(),
            crate::app::AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.backend.set_offline(true);
        app.settings.winamp_window = true;
        assert!(!app.is_connected());
        app.show_music();
        assert!(found_rows(&app, None).iter().all(|row| row.heading));
        app.add_music_folders(vec!["/music".into(), "/music".into()]);
        assert_eq!(app.settings.music_folders, ["/music"]);
        let song = |artist: &str, title: &str| {
            std::sync::Arc::new(crate::deck::Song {
                path: format!("/music/{title}.mp3").into(),
                artist: artist.into(),
                title: title.into(),
                duration_ms: 60_000,
                ..Default::default()
            })
        };
        app.deck.library = crate::deck::Library {
            songs: vec![
                song("Abba", "One"),
                song("Zed", "Two"),
                song("Zed", "Three"),
            ]
            .into(),
            missing: vec!["/pc".into()],
            unplayable: 2,
            reading: None,
        };
        let shown = |app: &App| -> Vec<String> {
            let rows = found_rows(app, None);
            rows.into_iter().map(|row| row.label).collect()
        };
        assert_eq!(
            shown(&app),
            [
                "My music (3), 2 files can't play",
                "Not connected: /pc",
                "1. Abba - One",
                "2. Zed - Two",
                "3. Zed - Three"
            ]
        );
        app.search.query = "zed".into();
        let rows = found_rows(&app, None);
        assert_eq!(rows.len(), 3);
        play_found(&mut app, &rows, 2);
        app.apply_actions(&ctx);
        let on = |app: &App| app.now_playing().map(|now| (now.title, now.playing));
        assert_eq!(on(&app), Some(("Three".into(), true)));
        for (action, expected) in [
            (Action::TogglePlay, ("Three", false)),
            (Action::TogglePlay, ("Three", true)),
            (Action::Next, ("Two", true)),
        ] {
            app.apply(action, &ctx);
            assert_eq!(on(&app), Some((expected.0.into(), expected.1)));
        }
        let one = app.deck.library.songs[0].uri();
        assert!(app.can_queue(&one) && !app.can_queue("spotify:track:x"));
        app.apply(
            Action::AddToQueue {
                uri: one,
                label: String::new(),
            },
            &ctx,
        );
        let now = app.now_playing();
        let labels: Vec<_> = rows_of(&app, now.as_ref());
        assert_eq!(labels, ["1. Zed - Two", "2. Abba - One", "3. Zed - Three"]);
        app.apply(Action::SetVolume(40), &ctx);
        app.apply(Action::ToggleMute, &ctx);
        assert_eq!(app.now_playing().unwrap().volume_percent, 0);
        app.apply(Action::ToggleMute, &ctx);
        assert_eq!(app.now_playing().unwrap().volume_percent, 40);
        // A song from Spotify takes over.
        app.apply(
            Action::PlayUris {
                uris: vec!["spotify:track:x".into()],
                index: 0,
            },
            &ctx,
        );
        assert!(!app.deck.active());
        app.backend.shutdown();
    }

    fn rows_of(app: &App, now: Option<&NowPlaying>) -> Vec<String> {
        rows(app, now).0.into_iter().map(|row| row.label).collect()
    }

    /// A title that reads right to left goes against the right edge even
    /// when the number and the artist in front of it read left to right.
    #[test]
    fn a_right_to_left_title_is_placed_by_its_own_direction() {
        let title = "\u{644}\u{64a}\u{644} \u{637}\u{648}\u{64a}\u{644}";
        let label = format!("3. Kasia & Noa - {title}");
        assert!(
            !crate::bidi::is_rtl(&label),
            "the label reads left to right"
        );
        assert!(crate::bidi::is_rtl(title));
        assert_eq!(title_x(10, 4, 100, 60, title), 10 + 4 + 100 - 60);
        assert_eq!(title_x(10, 4, 100, 60, "Tel Aviv Nights"), 14);
        // A title wider than its room starts at the room's left edge.
        assert_eq!(title_x(10, 4, 100, 160, title), 14);
    }

    /// REM's Remove selected names queue rows, not list rows: the list
    /// opens with the playing song, so a selected line sits one below its
    /// place in the queue. Only the songs the user queued go (#721).
    #[test]
    fn remove_selected_takes_the_selected_queued_songs() {
        use crate::app::AppOptions;
        use crate::paths::AppDirs;
        use crate::settings::Settings;
        use egui::accesskit::{Action as Access, ActionRequest, Role, TreeId};

        let root =
            std::env::temp_dir().join(format!("spotifast-winamp-remove-{}", std::process::id()));
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let waker = crate::backend::Waker::default();
        let mut app = App::new(
            &waker,
            AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        crate::demo::populate(&mut app);
        let now = app.now_playing();
        app.local_ready = true;
        app.local.track = Some(crate::player::LocalTrack {
            uri: now.as_ref().unwrap().uri.clone(),
            ..Default::default()
        });
        app.local.playback = crate::player::Playback::Paused;
        let queued: Vec<String> = app.queue.get().unwrap().queue[..2]
            .iter()
            .map(|item| item.uri().to_string())
            .collect();
        app.manual_queue = queued.clone();
        let (rows, _) = rows(&app, now.as_ref());
        assert!(rows[0].current);
        // The second queued song, and the first song of Next up after it.
        app.winamp.playlist_selection.extend([2, 3]);

        let frame = |app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| rem_menu(app, ui, &rows),
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let tree = frame(&mut app, vec![]);
        let remove = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.label() == Some("Remove selected") && node.role() == Role::Button
            })
            .unwrap()
            .0;
        frame(
            &mut app,
            vec![egui::Event::AccessKitActionRequest(ActionRequest {
                target_tree: TreeId::ROOT,
                target_node: remove,
                action: Access::Click,
                data: None,
            })],
        );
        assert!(
            matches!(
                app.actions.as_slice(),
                [Action::RemoveFromQueue { rows }] if *rows == [(1, queued[1].clone())]
            ),
            "{:?}",
            app.actions
        );
        assert!(app.winamp.playlist_selection.is_empty());
        app.backend.shutdown();
    }
}
