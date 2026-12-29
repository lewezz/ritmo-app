//! Builds the main window. Holds views only; behaviour lives in the controller.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly, Message, sel};
use objc2_app_kit::{
    NSAccessibility, NSBackingStoreType, NSButton, NSColor, NSFont, NSFontWeightSemibold, NSImage,
    NSImageView, NSLayoutAttribute, NSLayoutConstraint, NSLayoutConstraintOrientation,
    NSLineBreakMode, NSMenu, NSMenuDelegate, NSScrollView, NSSearchField, NSSegmentSwitchTracking,
    NSSegmentedControl, NSSplitViewController, NSSplitViewItem, NSStackView,
    NSStackViewDistribution, NSTableCellView, NSTableColumn, NSTableView, NSTableViewDataSource,
    NSTableViewDelegate, NSTableViewStyle, NSTextAlignment, NSTextField, NSTextFieldDelegate,
    NSUserInterfaceLayoutOrientation, NSView, NSViewController, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSArray, NSEdgeInsets, NSPoint, NSRect, NSSize, NSString, ns_string};

use crate::presenter::{Row, Section};
use crate::strings;

/// Most actions with a button. The rest of the row are only in the menu.
const ACTION_BUTTONS: usize = 5;
const CARD_BUTTONS: usize = 5;

/// Highlighted area at the top of Today.
pub struct CardView {
    pub view: Retained<NSStackView>,
    pub label: Retained<NSTextField>,
    pub title: Retained<NSTextField>,
    pub text: Retained<NSTextField>,
    pub buttons: Vec<Retained<NSButton>>,
}

pub struct MainWindow {
    pub window: Retained<NSWindow>,
    pub sidebar: Retained<NSTableView>,
    pub capture: Retained<NSTextField>,
    pub capture_button: Retained<NSButton>,
    pub heading: Retained<NSTextField>,
    pub caption: Retained<NSTextField>,
    pub card: CardView,
    pub filter: Retained<NSSegmentedControl>,
    pub search: Retained<NSSearchField>,
    /// Previous, today and next dates of the agenda.
    pub agenda: [Retained<NSButton>; 3],
    /// Leaves the project that is open.
    pub back: Retained<NSButton>,
    /// Creates whatever the section is about.
    pub create: Retained<NSButton>,
    pub list: Retained<NSTableView>,
    pub empty: Retained<NSTextField>,
    pub actions: Vec<Retained<NSButton>>,
    pub status: Retained<NSTextField>,
    pub undo: Retained<NSButton>,
}

pub fn label(text: &str, mtm: MainThreadMarker) -> Retained<NSTextField> {
    NSTextField::labelWithString(&NSString::from_str(text), mtm)
}

pub fn activate(constraints: &[Retained<NSLayoutConstraint>]) {
    NSLayoutConstraint::activateConstraints(&NSArray::from_retained_slice(constraints));
}

pub fn stack(
    orientation: NSUserInterfaceLayoutOrientation,
    views: &[&NSView],
    mtm: MainThreadMarker,
) -> Retained<NSStackView> {
    let stack = NSStackView::stackViewWithViews(&NSArray::from_slice(views), mtm);
    stack.setOrientation(orientation);
    stack.setSpacing(8.0);
    stack
}

/// Fills `parent` with `child`, leaving `margin` points around it.
pub fn fill(parent: &NSView, child: &NSView, margin: f64) {
    child.setTranslatesAutoresizingMaskIntoConstraints(false);
    parent.addSubview(child);
    activate(&[
        child
            .leadingAnchor()
            .constraintEqualToAnchor_constant(&parent.leadingAnchor(), margin),
        child
            .trailingAnchor()
            .constraintEqualToAnchor_constant(&parent.trailingAnchor(), -margin),
        child
            .topAnchor()
            .constraintEqualToAnchor_constant(&parent.safeAreaLayoutGuide().topAnchor(), margin),
        child
            .bottomAnchor()
            .constraintEqualToAnchor_constant(&parent.bottomAnchor(), -margin),
    ]);
}

fn table(name: &str, mtm: MainThreadMarker) -> (Retained<NSTableView>, Retained<NSScrollView>) {
    let table = NSTableView::new(mtm);
    let column = NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm), ns_string!("main"));
    table.addTableColumn(&column);
    table.setHeaderView(None);
    table.setAllowsMultipleSelection(false);
    table.setAccessibilityLabel(Some(&NSString::from_str(name)));
    let scroll = NSScrollView::new(mtm);
    scroll.setDocumentView(Some(&table));
    scroll.setHasVerticalScroller(true);
    scroll.setAutohidesScrollers(true);
    scroll.setDrawsBackground(false);
    (table, scroll)
}

impl MainWindow {
    /// `target` receives the actions and must outlive the window.
    pub fn new<T>(target: &T, mtm: MainThreadMarker) -> Self
    where
        T: NSTableViewDataSource
            + NSTableViewDelegate
            + NSMenuDelegate
            + NSTextFieldDelegate
            + AsRef<AnyObject>
            + Message,
    {
        const HORIZONTAL: NSUserInterfaceLayoutOrientation =
            NSUserInterfaceLayoutOrientation::Horizontal;
        let object: &AnyObject = target.as_ref();
        let button = |title: &str, action| {
            // SAFETY: the target implements `action` with one object argument
            // and outlives the button.
            unsafe {
                NSButton::buttonWithTitle_target_action(
                    &NSString::from_str(title),
                    Some(object),
                    Some(action),
                    mtm,
                )
            }
        };

        let (sidebar, sidebar_scroll) = table(strings::SECTIONS_LABEL, mtm);
        sidebar.setStyle(NSTableViewStyle::SourceList);
        sidebar.setRowHeight(28.0);
        sidebar.setAllowsEmptySelection(false);
        let sidebar_view = NSView::new(mtm);
        fill(&sidebar_view, &sidebar_scroll, 0.0);

        let capture = NSTextField::textFieldWithString(ns_string!(""), mtm);
        capture.setPlaceholderString(Some(&NSString::from_str(strings::CAPTURE_PLACEHOLDER)));
        capture.setAccessibilityLabel(Some(&NSString::from_str(strings::CAPTURE_LABEL)));
        capture.setFont(Some(&NSFont::systemFontOfSize(15.0)));
        let capture_button = button(strings::CAPTURE_BUTTON, sel!(submitCapture:));
        let capture_row = stack(HORIZONTAL, &[&capture, &capture_button], mtm);

        let heading = label("", mtm);
        // SAFETY: reading an immutable AppKit constant.
        let semibold = unsafe { NSFontWeightSemibold };
        heading.setFont(Some(&NSFont::systemFontOfSize_weight(24.0, semibold)));
        let caption = label("", mtm);
        caption.setTextColor(Some(&NSColor::secondaryLabelColor()));
        // SAFETY: the target implements `changeFilter:` and outlives the control.
        let filter = unsafe {
            NSSegmentedControl::segmentedControlWithLabels_trackingMode_target_action(
                &NSArray::new(),
                NSSegmentSwitchTracking::SelectOne,
                Some(object),
                Some(sel!(changeFilter:)),
                mtm,
            )
        };
        filter.setAccessibilityLabel(Some(&NSString::from_str(strings::FILTER_LABEL)));
        let search = NSSearchField::new(mtm);
        let placeholder = NSString::from_str(strings::SEARCH_PLACEHOLDER);
        search.setPlaceholderString(Some(&placeholder));
        search.setAccessibilityLabel(Some(&NSString::from_str(strings::SEARCH)));
        search.setSendsSearchStringImmediately(true);
        // SAFETY: the target implements `searchChanged:` and outlives the field.
        unsafe {
            search.setTarget(Some(object));
            search.setAction(Some(sel!(searchChanged:)));
        }
        let create = button(strings::NEW_TASK, sel!(newItem:));
        let back = button(strings::ALL_PROJECTS, sel!(closeProject:));
        let agenda = [
            ("‹", strings::PREVIOUS, -1),
            (strings::TODAY, strings::GO_TODAY, 0),
            ("›", strings::NEXT, 1),
        ]
        .map(|(title, name, direction)| {
            let button = button(title, sel!(moveAgenda:));
            let name = NSString::from_str(name);
            button.setAccessibilityLabel(Some(&name));
            button.setToolTip(Some(&name));
            button.setTag(direction);
            button
        });
        let [previous, now, next] = &agenda;
        let filter_row = stack(
            HORIZONTAL,
            &[
                &back,
                &filter,
                &search,
                previous,
                now,
                next,
                &spacer(mtm),
                &create,
            ],
            mtm,
        );

        let card_label = label("", mtm);
        card_label.setTextColor(Some(&NSColor::secondaryLabelColor()));
        let card_title = NSTextField::wrappingLabelWithString(ns_string!(""), mtm);
        card_title.setFont(Some(&NSFont::systemFontOfSize_weight(18.0, semibold)));
        card_title.setMaximumNumberOfLines(3);
        let card_text = NSTextField::wrappingLabelWithString(ns_string!(""), mtm);
        card_text.setMaximumNumberOfLines(4);
        let card_buttons: Vec<_> = (0..CARD_BUTTONS)
            .map(|index| {
                let button = button("", sel!(performCardButton:));
                button.setTag(index as isize);
                button
            })
            .collect();
        let views: Vec<&NSView> = card_buttons.iter().map(|b| &***b as &NSView).collect();
        let card_row = stack(HORIZONTAL, &views, mtm);
        let card_view = stack(
            NSUserInterfaceLayoutOrientation::Vertical,
            &[&card_label, &card_title, &card_text, &card_row],
            mtm,
        );
        card_view.setAlignment(NSLayoutAttribute::Leading);
        card_view.setCustomSpacing_afterView(2.0, &card_label);
        card_view.setCustomSpacing_afterView(4.0, &card_title);
        let card = CardView {
            view: card_view,
            label: card_label,
            title: card_title,
            text: card_text,
            buttons: card_buttons,
        };

        let (list, list_scroll) = table("", mtm);
        list.setStyle(NSTableViewStyle::Inset);
        list.setRowHeight(44.0);
        let empty = NSTextField::wrappingLabelWithString(ns_string!(""), mtm);
        empty.setAlignment(NSTextAlignment::Center);
        empty.setTextColor(Some(&NSColor::secondaryLabelColor()));
        empty.setTranslatesAutoresizingMaskIntoConstraints(false);
        let list_area = NSView::new(mtm);
        fill(&list_area, &list_scroll, 0.0);
        list_area.addSubview(&empty);

        let actions: Vec<_> = (0..ACTION_BUTTONS)
            .map(|_| button("", sel!(performRowAction:)))
            .collect();
        let action_views: Vec<&NSView> = actions.iter().map(|b| &***b as &NSView).collect();
        let action_row = stack(HORIZONTAL, &action_views, mtm);

        let status = label("", mtm);
        status.setTextColor(Some(&NSColor::secondaryLabelColor()));
        status.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        status.setSelectable(true);
        shrinks(&status);
        let undo = button(strings::MENU_UNDO, sel!(undoLast:));
        let status_row = stack(HORIZONTAL, &[&status, &spacer(mtm), &undo], mtm);

        let content = stack(
            NSUserInterfaceLayoutOrientation::Vertical,
            &[
                &capture_row,
                &heading,
                &caption,
                &card.view,
                &filter_row,
                &list_area,
                &action_row,
                &status_row,
            ],
            mtm,
        );
        content.setAlignment(NSLayoutAttribute::Leading);
        content.setDistribution(NSStackViewDistribution::Fill);
        content.setCustomSpacing_afterView(20.0, &capture_row);
        content.setCustomSpacing_afterView(2.0, &heading);
        content.setCustomSpacing_afterView(12.0, &caption);
        let content_view = NSView::new(mtm);
        fill(&content_view, &content, 20.0);
        let full_width = |view: &NSView| {
            view.widthAnchor()
                .constraintEqualToAnchor(&content.widthAnchor())
        };
        activate(&[
            full_width(&capture_row),
            full_width(&card.view),
            full_width(&filter_row),
            full_width(&list_area),
            search.widthAnchor().constraintEqualToConstant(320.0),
            full_width(&status_row),
            list_area
                .heightAnchor()
                .constraintGreaterThanOrEqualToConstant(120.0),
            empty
                .centerXAnchor()
                .constraintEqualToAnchor(&list_area.centerXAnchor()),
            empty
                .centerYAnchor()
                .constraintEqualToAnchor(&list_area.centerYAnchor()),
            empty
                .widthAnchor()
                .constraintLessThanOrEqualToAnchor(&list_area.widthAnchor()),
        ]);

        let split = NSSplitViewController::new(mtm);
        let sidebar_item =
            NSSplitViewItem::sidebarWithViewController(&view_controller(&sidebar_view, mtm));
        sidebar_item.setMinimumThickness(160.0);
        sidebar_item.setMaximumThickness(260.0);
        sidebar_item.setCanCollapse(false);
        let content_item =
            NSSplitViewItem::splitViewItemWithViewController(&view_controller(&content_view, mtm));
        content_item.setMinimumThickness(560.0);
        split.addSplitViewItem(&sidebar_item);
        split.addSplitViewItem(&content_item);

        // SAFETY: `setReleasedWhenClosed(false)` below keeps ownership in Rust.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(860.0, 620.0)),
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Miniaturizable
                    | NSWindowStyleMask::Resizable
                    | NSWindowStyleMask::FullSizeContentView,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: the window is retained by `MainWindow`, not by AppKit.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str(strings::APP_NAME));
        window.setContentViewController(Some(&split));
        window.setContentMinSize(NSSize::new(770.0, 500.0));
        window.setContentSize(NSSize::new(860.0, 620.0));
        window.center();
        window.setFrameAutosaveName(ns_string!("main"));
        window.setInitialFirstResponder(Some(&capture));

        // SAFETY: data source, delegate and target are weak references to the
        // target, which outlives these views.
        unsafe {
            for table in [&sidebar, &list] {
                table.setDataSource(Some(ProtocolObject::from_ref(target)));
                table.setDelegate(Some(ProtocolObject::from_ref(target)));
            }
            let menu = NSMenu::new(mtm);
            menu.setDelegate(Some(ProtocolObject::from_ref(target)));
            list.setMenu(Some(&menu));
            list.setTarget(Some(object));
            list.setDoubleAction(Some(sel!(openRow:)));
            capture.setDelegate(Some(ProtocolObject::from_ref(target)));
        }

        Self {
            window,
            sidebar,
            capture,
            capture_button,
            heading,
            caption,
            card,
            filter,
            search,
            agenda,
            back,
            create,
            list,
            empty,
            actions,
            status,
            undo,
        }
    }
}

fn view_controller(view: &NSView, mtm: MainThreadMarker) -> Retained<NSViewController> {
    let controller = NSViewController::new(mtm);
    controller.setView(view);
    controller
}

/// Invisible view that takes the free space of a row.
pub fn spacer(mtm: MainThreadMarker) -> Retained<NSView> {
    let view = NSView::new(mtm);
    view.setContentHuggingPriority_forOrientation(1.0, NSLayoutConstraintOrientation::Horizontal);
    view
}

/// Lets a label be truncated instead of widening the window.
fn shrinks(view: &NSView) {
    view.setContentCompressionResistancePriority_forOrientation(
        250.0,
        NSLayoutConstraintOrientation::Horizontal,
    );
}

pub fn sidebar_cell(section: Section, count: usize, mtm: MainThreadMarker) -> Retained<NSView> {
    let title = NSString::from_str(section.title());
    let image = NSImageView::new(mtm);
    image.setImage(
        NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &NSString::from_str(section.symbol()),
            None,
        )
        .as_deref(),
    );
    let text = label(section.title(), mtm);
    let badge = label(
        &if count > 0 {
            count.to_string()
        } else {
            String::new()
        },
        mtm,
    );
    badge.setTextColor(Some(&NSColor::secondaryLabelColor()));
    let row = stack(
        NSUserInterfaceLayoutOrientation::Horizontal,
        &[&image, &text, &spacer(mtm), &badge],
        mtm,
    );
    let cell = NSTableCellView::new(mtm);
    fill(&cell, &row, 0.0);
    // SAFETY: both are subviews of the cell, so they live as long as it does.
    unsafe {
        cell.setTextField(Some(&text));
        cell.setImageView(Some(&image));
    }
    cell.setToolTip(Some(&title));
    Retained::into_super(cell)
}

pub fn row_cell(row: &Row, mtm: MainThreadMarker) -> Retained<NSView> {
    let title = label(&row.title, mtm);
    if row.id.is_none() {
        title.setFont(Some(
            &NSFont::boldSystemFontOfSize(NSFont::systemFontSize()),
        ));
        title.setTextColor(Some(&NSColor::secondaryLabelColor()));
    }
    title.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    title.setToolTip(Some(&NSString::from_str(&row.title)));
    shrinks(&title);
    let lines = stack(NSUserInterfaceLayoutOrientation::Vertical, &[&title], mtm);
    if !row.subtitle.is_empty() {
        let subtitle = label(&row.subtitle, mtm);
        subtitle.setFont(Some(&NSFont::systemFontOfSize(
            NSFont::smallSystemFontSize(),
        )));
        subtitle.setTextColor(Some(&NSColor::secondaryLabelColor()));
        subtitle.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        subtitle.setToolTip(Some(&NSString::from_str(&row.subtitle)));
        shrinks(&subtitle);
        lines.addArrangedSubview(&subtitle);
    }
    lines.setAlignment(NSLayoutAttribute::Leading);
    lines.setSpacing(2.0);
    lines.setEdgeInsets(NSEdgeInsets {
        top: 0.0,
        left: 4.0,
        bottom: 0.0,
        right: 4.0,
    });
    let cell = NSTableCellView::new(mtm);
    lines.setTranslatesAutoresizingMaskIntoConstraints(false);
    cell.addSubview(&lines);
    activate(&[
        lines
            .leadingAnchor()
            .constraintEqualToAnchor(&cell.leadingAnchor()),
        lines
            .trailingAnchor()
            .constraintEqualToAnchor(&cell.trailingAnchor()),
        lines
            .centerYAnchor()
            .constraintEqualToAnchor(&cell.centerYAnchor()),
    ]);
    // SAFETY: the label is a descendant of the cell, so it lives as long as it does.
    unsafe { cell.setTextField(Some(&title)) };
    Retained::into_super(cell)
}
