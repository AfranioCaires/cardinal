//! Embedded resources served to GPUI through [`AppAssets`].
//!
//! Icons come from two sets: `Picked`, the subset the app uses beyond the
//! component library, and `Defaults`, the icons `gpui_component` expects to find by
//! path. Database brand logos in `assets/brands` are embedded here directly.
//! An icon missing from the `Picked` list fails to load at run time without an error.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

gpui_kit_assets::icon_assets!(
    Picked,
    [
        ArrowDown,
        ArrowLeft,
        ArrowUp,
        AArrowDown,
        AArrowUp,
        Baseline,
        Bold,
        Highlighter,
        ImagePlus,
        Italic,
        Keyboard,
        RemoveFormatting,
        Strikethrough,
        TextAlignCenter,
        TextAlignEnd,
        TextAlignStart,
        TextAlignJustify,
        Underline,
        Heading1,
        Heading2,
        Heading3,
        Image,
        List,
        ListOrdered,
        SeparatorHorizontal,
        SquareCode,
        SquareSplitVertical,
        Table,
        TableOfContents,
        TextQuote,
        Cylinder,
        FileCode,
        ShieldCheck,
        SlidersHorizontal,
        BookmarkPlus,
        AppWindow,
        Boxes,
        Brush,
        Clock,
        GitFork,
        House,
        Kanban,
        Languages,
        LayoutGrid,
        Star,
        Workflow,
        Check,
        CircleCheck,
        ChevronDown,
        ChevronUp,
        Copy,
        Download,
        ExternalLink,
        Eye,
        EyeOff,
        Files,
        Folder,
        Info,
        Database,
        Grid3x3,
        Layers,
        LayoutDashboard,
        Lock,
        LockOpen,
        Magnet,
        MessageSquare,
        Moon,
        Network,
        Palette,
        Accessibility,
        PanelLeftClose,
        PanelLeftOpen,
        PanelRight,
        PanelRightClose,
        Pencil,
        Pin,
        Ellipsis,
        ChevronRight,
        Plus,
        RefreshCw,
        ScanEye,
        Search,
        Server,
        Settings,
        Shapes,
        Sun,
        Trash,
        TriangleAlert,
        Upload,
        X,
    ]
);

macro_rules! component_defaults {
    ($($icon:ident => $path:literal),* $(,)?) => {
        gpui_kit_assets::icon_assets!(Defaults, [$($icon),*]);
    };
}
gpui_kit_assets::__component_icon_names!(component_defaults);

const BRANDS: &[(&str, &[u8])] = &[
    (
        "brands/postgresql.svg",
        include_bytes!("../assets/brands/postgresql.svg"),
    ),
    (
        "brands/mysql.svg",
        include_bytes!("../assets/brands/mysql.svg"),
    ),
    (
        "brands/sqlite.svg",
        include_bytes!("../assets/brands/sqlite.svg"),
    ),
    (
        "brands/prisma.svg",
        include_bytes!("../assets/brands/prisma.svg"),
    ),
];

/// GPUI [`AssetSource`] that resolves brand logos first, then the picked icons,
/// then the component defaults. A path that none of them know yields `Ok(None)`.
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, bytes)) = BRANDS.iter().find(|(p, _)| *p == path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        if let Some(found) = Picked.load(path)? {
            return Ok(Some(found));
        }
        Defaults.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut out: Vec<SharedString> = BRANDS
            .iter()
            .filter(|(p, _)| p.starts_with(path))
            .map(|(p, _)| (*p).into())
            .collect();
        out.extend(Picked.list(path)?);
        out.extend(Defaults.list(path)?);
        Ok(out)
    }
}
