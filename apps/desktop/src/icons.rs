//! Welcome-screen glyphs vendored from the reference's JetBrains expui set
//! (`src/ui/expui/**.svg` on this branch, Apache-2.0 per `THIRD_PARTY_LICENSES.md`), converted
//! to Rune static `Icon`s exactly the way the reference renderer does: monochrome greys become
//! `currentColor` so the element's ink drives them (Welcome.module.css sets `--icon-color`
//! per region). Bodies kept verbatim (viewBox 0 0 16 16 → `view: 16.0`).

use rune::Icon;

/// `general/settings.svg` (gear "Manage" button; WelcomeView.tsx:47).
pub static SETTINGS: Icon = Icon {
    name: "gr-settings",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M3.22655 4.36961C2.92233 4.76924 2.66735 5.20781 2.47037 5.67626L3.30992 7.0943C3.6406 7.65283 3.6406 8.34718 3.30992 8.9057L2.47037 10.3237C2.66736 10.7922 2.92233 11.2308 3.22656 11.6304L4.87261 11.6124C5.52165 11.6053 6.12297 11.9524 6.44133 12.5181L7.24899 13.953C7.49593 13.984 7.74792 14 8.00408 14C8.2602 14 8.51214 13.984 8.75904 13.9531L9.56671 12.5181C9.88507 11.9524 10.4864 11.6053 11.1354 11.6124L12.7816 11.6304C13.0858 11.2308 13.3408 10.7923 13.5377 10.3239L12.6981 8.9057C12.3674 8.34718 12.3674 7.65283 12.6981 7.0943L13.5377 5.67613C13.3408 5.20773 13.0858 4.76921 12.7816 4.36961L11.1354 4.38764C10.4864 4.39475 9.88507 4.04758 9.56671 3.48194L8.75904 2.04693C8.51214 2.01599 8.2602 2 8.00408 2C7.74792 2 7.49594 2.016 7.24899 2.04695L6.44133 3.48194C6.12297 4.04758 5.52165 4.39475 4.87261 4.38764L3.22655 4.36961ZM10.655 8.00001C10.655 9.46412 9.46811 10.651 8.004 10.651C6.5399 10.651 5.353 9.46412 5.353 8.00001C5.353 6.53591 6.5399 5.34902 8.004 5.34902C9.46811 5.34902 10.655 6.53591 10.655 8.00001ZM4.88356 3.3877C5.16752 3.39081 5.4306 3.23892 5.56988 2.99146L6.43817 1.44875C6.54914 1.25159 6.7401 1.1101 6.96387 1.07676C7.30327 1.0262 7.65062 1 8.00408 1C8.3575 1 8.7048 1.02619 9.04414 1.07674C9.26792 1.11007 9.45889 1.25157 9.56986 1.44873L10.4382 2.99146C10.5774 3.23892 10.8405 3.39081 11.1245 3.3877L12.8938 3.36832C13.1196 3.36585 13.3372 3.46012 13.4781 3.63661C13.9099 4.17766 14.2632 4.78416 14.5207 5.43884C14.6034 5.6491 14.5763 5.88489 14.4612 6.07931L13.5586 7.60376C13.4139 7.84811 13.4139 8.15189 13.5586 8.39625L14.4612 9.92069C14.5763 10.1151 14.6034 10.3509 14.5207 10.5612C14.2632 11.2158 13.9099 11.8223 13.4781 12.3634C13.3372 12.5399 13.1196 12.6342 12.8938 12.6317L11.1245 12.6123C10.8405 12.6092 10.5774 12.7611 10.4382 13.0085L9.56986 14.5513C9.45889 14.7484 9.26792 14.8899 9.04414 14.9233C8.7048 14.9738 8.3575 15 8.00408 15C7.65062 15 7.30327 14.9738 6.96387 14.9232C6.7401 14.8899 6.54914 14.7484 6.43817 14.5512L5.56988 13.0085C5.4306 12.7611 5.16752 12.6092 4.88356 12.6123L3.1144 12.6317C2.8886 12.6342 2.67096 12.5399 2.5301 12.3634C2.09822 11.8223 1.74489 11.2158 1.48738 10.561C1.40469 10.3508 1.43184 10.115 1.54695 9.92057L2.44942 8.39625C2.5941 8.15189 2.5941 7.84811 2.44942 7.60376L1.54695 6.07944C1.43184 5.88502 1.40469 5.64924 1.48738 5.43898C1.74489 4.78425 2.09822 4.1777 2.53009 3.63661C2.67096 3.46012 2.8886 3.36585 3.1144 3.36832L4.88356 3.3877ZM9.655 8.00001C9.655 8.91183 8.91582 9.65101 8.004 9.65101C7.09218 9.65101 6.353 8.91183 6.353 8.00001C6.353 7.08819 7.09218 6.34902 8.004 6.34902C8.91582 6.34902 9.655 7.08819 9.655 8.00001Z" fill="currentColor"/>"##,
};

/// `general/vcs.svg` — the reference's `branch` icon (icons.tsx maps branch → vcs).
pub static BRANCH: Icon = Icon {
    name: "gr-branch",
    view: 16.0,
    body: r##"<circle cx="4.5" cy="4" r="2" stroke="currentColor"/>
<path d="M4.5 11.5H8.5C9.60457 11.5 10.5 10.6046 10.5 9.5V9.5V8" stroke="currentColor"/>
<path d="M4.5 6.5L4.5 14.5" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/>
<circle cx="10.5" cy="6" r="2" stroke="currentColor"/>"##,
};

/// `general/moreVertical.svg` — the row trailing "⋮" (icons.tsx:217 `more`).
pub static MORE_VERTICAL: Icon = Icon {
    name: "gr-more",
    view: 16.0,
    body: r##"<circle cx="8" cy="3" r="1" fill="currentColor"/>
<circle cx="8" cy="8" r="1" fill="currentColor"/>
<circle cx="8" cy="13" r="1" fill="currentColor"/>"##,
};

/// `general/chevronDown.svg`.
pub static CHEVRON_DOWN: Icon = Icon {
    name: "gr-chevron-down",
    view: 16.0,
    body: r##"<path d="M11.5 6.25L8 9.75L4.5 6.25" stroke="currentColor" stroke-linecap="round"/>"##,
};

/// `general/chevronRight.svg`.
pub static CHEVRON_RIGHT: Icon = Icon {
    name: "gr-chevron-right",
    view: 16.0,
    body: r##"<path d="M6 11.5L9.5 8L6 4.5" stroke="currentColor" stroke-linecap="round"/>"##,
};

/// `general/copy.svg`.
pub static COPY: Icon = Icon {
    name: "gr-copy",
    view: 16.0,
    body: r##"<rect x="2.5" y="3.5" width="9" height="10" rx="1.5" stroke="currentColor"/>
<rect x="5" y="6" width="4" height="1" rx="0.5" fill="currentColor"/>
<rect x="5" y="8" width="4" height="1" rx="0.5" fill="currentColor"/>
<rect x="5" y="10" width="4" height="1" rx="0.5" fill="currentColor"/>
<path fill-rule="evenodd" clip-rule="evenodd" d="M11.0017 2H11.5998C12.373 2 12.9998 2.6268 12.9998 3.4V3.91081C13.0011 3.94038 13.0017 3.97011 13.0017 4V11.5482C13.6063 11.1124 13.9998 10.4021 13.9998 9.6V3.4C13.9998 2.07452 12.9253 1 11.5998 1H6.39978C5.59677 1 4.88587 1.39437 4.4502 2H6.39978H11.0017Z" fill="currentColor"/>"##,
};

/// `general/close.svg`.
pub static CLOSE: Icon = Icon {
    name: "gr-close",
    view: 16.0,
    body: r##"<path d="M3.5 12.5L12.5 3.5M12.5 12.5L3.5 3.5" stroke="currentColor" stroke-linecap="round"/>"##,
};

/// `general/edit.svg`.
pub static EDIT: Icon = Icon {
    name: "gr-edit",
    view: 16.0,
    body: r##"<path d="M11.5973 7.65471L13.6882 5.56049C14.1053 5.15406 14.1003 4.49602 13.6948 4.08627L12.0267 2.3136L12.0224 2.30932C11.6123 1.90004 10.942 1.89327 10.5331 2.31079L8.3867 4.44406M11.5973 7.65471L8.3867 4.44406M11.5973 7.65471L5.74041 13.5H2.50036L2.5 10.32L8.3867 4.44406" stroke="currentColor" stroke-miterlimit="10"/>"##,
};

/// `general/add.svg` (the `plus` icon of groupMenu item 2).
pub static PLUS: Icon = Icon {
    name: "gr-plus",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M7.5 1C7.77614 1 8 1.22386 8 1.5V7H13.5C13.7761 7 14 7.22386 14 7.5C14 7.77614 13.7761 8 13.5 8H8V13.5C8 13.7761 7.77614 14 7.5 14C7.22386 14 7 13.7761 7 13.5V8H1.5C1.22386 8 1 7.77614 1 7.5C1 7.22386 1.22386 7 1.5 7H7V1.5C7 1.22386 7.22386 1 7.5 1Z" fill="currentColor"/>"##,
};

/// `general/history.svg` (Recent Projects… actions).
pub static HISTORY: Icon = Icon {
    name: "gr-history",
    view: 16.0,
    body: r##"<circle cx="8" cy="8" r="6.5" stroke="currentColor"/>
<path d="M8 5V8L10.5 9.5" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/>"##,
};

/// `general/keyboard.svg` (Keymap… / Keymap Reference).
pub static KEYBOARD: Icon = Icon {
    name: "gr-keyboard",
    view: 16.0,
    body: r##"<path d="M4 5H3V6H4V5Z" fill="currentColor"/>
<path d="M5 7H4V8H5V7Z" fill="currentColor"/>
<path d="M7 5H8V6H7V5Z" fill="currentColor"/>
<path d="M9 7H8V8H9V7Z" fill="currentColor"/>
<path d="M5 5H6V6H5V5Z" fill="currentColor"/>
<path d="M7 7H6V8H7V7Z" fill="currentColor"/>
<path d="M9 5H10V6H9V5Z" fill="currentColor"/>
<path d="M12 5H11V6H12V5Z" fill="currentColor"/>
<path d="M10 7H11V8H10V7Z" fill="currentColor"/>
<path d="M10 10H5V11H10V10Z" fill="currentColor"/>
<path fill-rule="evenodd" clip-rule="evenodd" d="M0 4C0 2.89543 0.895431 2 2 2H13C14.1046 2 15 2.89543 15 4V12C15 13.1046 14.1046 14 13 14H2C0.89543 14 0 13.1046 0 12V4ZM2 3H13C13.5523 3 14 3.44772 14 4V12C14 12.5523 13.5523 13 13 13H2C1.44772 13 1 12.5523 1 12V4C1 3.44772 1.44772 3 2 3Z" fill="currentColor"/>"##,
};

/// `nodes/folder.svg` — the reference draws the `_dark` variant here (fill #43454A, stroke
/// --fg-icon), used by GroupRow, "Move to Group" and the logo fallback.
pub static FOLDER: Icon = Icon {
    name: "gr-folder",
    view: 16.0,
    body: r##"<path d="M8.10584 4.34613L8.25344 4.5H8.46667H13C13.8284 4.5 14.5 5.17157 14.5 6V12.1333C14.5 12.9529 13.932 13.5 13.3667 13.5H2.63333C2.06804 13.5 1.5 12.9529 1.5 12.1333V3.86667C1.5 3.04707 2.06804 2.5 2.63333 2.5H6.1217C6.25792 2.5 6.38824 2.55557 6.48253 2.65387L8.10584 4.34613Z" fill="#43454A" stroke="currentColor"/>"##,
};

/// The reference maps the `folder-open` icon name to `nodes/folder` as well
/// (`icons.tsx:36`), so it is the same body under its own name.
pub static FOLDER_OPEN: Icon = Icon {
    name: "gr-folder-open",
    view: 16.0,
    body: r##"<path d="M8.10584 4.34613L8.25344 4.5H8.46667H13C13.8284 4.5 14.5 5.17157 14.5 6V12.1333C14.5 12.9529 13.932 13.5 13.3667 13.5H2.63333C2.06804 13.5 1.5 12.9529 1.5 12.1333V3.86667C1.5 3.04707 2.06804 2.5 2.63333 2.5H6.1217C6.25792 2.5 6.38824 2.55557 6.48253 2.65387L8.10584 4.34613Z" fill="#43454A" stroke="currentColor"/>"##,
};

/// `ide/externalLink.svg` ("Show in Finder").
pub static EXTERNAL_LINK: Icon = Icon {
    name: "gr-external-link",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M5 5.5C5 5.22386 5.22386 5 5.5 5H11V10.5C11 10.7761 10.7761 11 10.5 11C10.2239 11 10 10.7761 10 10.5V6.70711L4.85355 11.8536C4.65829 12.0488 4.34171 12.0488 4.14645 11.8536C3.95118 11.6583 3.95118 11.3417 4.14645 11.1464L9.29289 6H5.5C5.22386 6 5 5.77614 5 5.5Z" fill="currentColor"/>"##,
};

/// Caption button (frameless title bar): Windows ▬ at 16/16, stroke currentColor.
pub static WINDOW_MINIMIZE: Icon = Icon {
    name: "gr-window-minimize",
    view: 16.0,
    body: r##"<path d="M3.5 8.5H12.5" stroke="currentColor"/>"##,
};

/// Caption button: Windows □.
pub static WINDOW_MAXIMIZE: Icon = Icon {
    name: "gr-window-maximize",
    view: 16.0,
    body: r##"<rect x="3.5" y="3.5" width="9" height="9" rx="1" stroke="currentColor"/>"##,
};

/// Caption button: Windows ✕ (same body as close.svg, its own icon identity).
pub static WINDOW_CLOSE: Icon = Icon {
    name: "gr-window-close",
    view: 16.0,
    body: r##"<path d="M3.5 12.5L12.5 3.5M12.5 12.5L3.5 3.5" stroke="currentColor" stroke-linecap="round"/>"##,
};
