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
pub static WINDOW_MINIMIZE: Icon =
    Icon { name: "gr-window-minimize", view: 16.0, body: r##"<path d="M3.5 8.5H12.5" stroke="currentColor"/>"## };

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

/// Caption button while maximized: `openidea/general/windowRestore.svg` (g02-5).
pub static WINDOW_RESTORE: Icon = Icon {
    name: "gr-window-restore",
    view: 16.0,
    body: r##"<rect x="3.5" y="5.5" width="7" height="7" rx="1" stroke="currentColor"/>
<path d="M5.5 3.5H11.5C12.0523 3.5 12.5 3.94772 12.5 4.5V10.5" stroke="currentColor"/>"##,
};

/// ☰ hamburger: `openidea/general/mainMenu.svg` (g02-6, MainMenu.tsx:208).
pub static MAIN_MENU: Icon = Icon {
    name: "gr-main-menu",
    view: 16.0,
    body: r##"<path d="M2.5 4H13.5M2.5 8H13.5M2.5 12H13.5" stroke="currentColor" stroke-linecap="round"/>"##,
};

/// `general/left.svg` — navigate.back's arrow-left (g02-77, icons.tsx:275).
pub static ARROW_LEFT: Icon = Icon {
    name: "gr-arrow-left",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M6.3464 3.64645C6.54166 3.45118 6.85824 3.45118 7.0535 3.64645C7.24877 3.84171 7.24877 4.15829 7.0535 4.35355L3.90352 7.50354L13.5035 7.50354C13.7797 7.50354 14.0035 7.7274 14.0035 8.00354C14.0035 8.27968 13.7797 8.50354 13.5035 8.50354L3.91059 8.50354L7.05351 11.6464C7.24877 11.8417 7.24877 12.1583 7.05351 12.3536C6.85824 12.5488 6.54166 12.5488 6.3464 12.3536L2.3464 8.35355L1.99284 8L2.3464 7.64645L6.3464 3.64645Z" fill="currentColor"/>"##,
};

/// `general/right.svg` — navigate.forward's arrow-right.
pub static ARROW_RIGHT: Icon = Icon {
    name: "gr-arrow-right",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M9.65355 12.3536C9.45829 12.5488 9.14171 12.5488 8.94645 12.3536C8.75118 12.1583 8.75118 11.8417 8.94645 11.6464L12.0894 8.50354L2.49646 8.50354C2.22032 8.50354 1.99646 8.27968 1.99646 8.00354C1.99646 7.7274 2.22032 7.50354 2.49646 7.50354L12.0964 7.50354L8.94645 4.35355C8.75118 4.15829 8.75118 3.84171 8.94645 3.64645C9.14171 3.45118 9.45829 3.45118 9.65355 3.64645L13.6536 7.64645L14.0071 8L13.6536 8.35355L9.65355 12.3536Z" fill="currentColor"/>"##,
};

/// `vcs/update.svg` — the branch popup's Update Project… icon (git-pull).
pub static GIT_PULL: Icon = Icon {
    name: "gr-git-pull",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M12.8536 3.85355C13.0488 3.65829 13.0488 3.34171 12.8536 3.14645C12.6583 2.95118 12.3417 2.95118 12.1464 3.14645L4 11.2929V5.5C4 5.22386 3.77614 5 3.5 5C3.22386 5 3 5.22386 3 5.5V12.5C3 12.5683 3.01368 12.6333 3.03844 12.6926C3.06171 12.7484 3.09556 12.8009 3.13998 12.847C3.14425 12.8514 3.1486 12.8557 3.15303 12.86C3.24295 12.9467 3.36525 13 3.5 13H10.5C10.7761 13 11 12.7761 11 12.5C11 12.2239 10.7761 12 10.5 12H4.70711L12.8536 3.85355Z" fill="currentColor"/>"##,
};

/// `vcs/push.svg` — Push…
pub static GIT_PUSH: Icon = Icon {
    name: "gr-git-push",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M3.14646 12.1464C2.9512 12.3417 2.9512 12.6583 3.14646 12.8536C3.34172 13.0488 3.6583 13.0488 3.85357 12.8536L12 4.70715V10.5C12 10.7761 12.2238 11 12.5 11C12.7761 11 13 10.7761 13 10.5V3.5C13 3.22386 12.7761 3 12.5 3H5.49997C5.22383 3 4.99997 3.22386 4.99997 3.5C4.99997 3.77614 5.22383 4 5.49997 4H11.2929L3.14646 12.1464Z" fill="currentColor"/>"##,
};

/// `vcs/fetch.svg` — the branches popup's Fetch button.
pub static GIT_FETCH: Icon = Icon {
    name: "gr-git-fetch",
    view: 16.0,
    body: r##"<path d="M12.8536 3.14645C13.0488 3.34171 13.0488 3.65829 12.8536 3.85355L11.4393 5.26777C11.2441 5.46303 10.9275 5.46303 10.7322 5.26777C10.537 5.0725 10.537 4.75592 10.7322 4.56066L12.1464 3.14645C12.3417 2.95118 12.6583 2.95118 12.8536 3.14645Z" fill="currentColor"/>
<path d="M10.0251 5.97487C10.2204 6.17014 10.2204 6.48672 10.0251 6.68198L8.61091 8.09619C8.41565 8.29146 8.09907 8.29146 7.90381 8.09619C7.70854 7.90093 7.70854 7.58435 7.90381 7.38909L9.31802 5.97487C9.51328 5.77961 9.82986 5.77961 10.0251 5.97487Z" fill="currentColor"/>
<path d="M7.1967 8.8033C7.39196 8.99856 7.39196 9.31515 7.1967 9.51041L5.78249 10.9246C5.58722 11.1199 5.27064 11.1199 5.07538 10.9246C4.88012 10.7294 4.88012 10.4128 5.07538 10.2175L6.48959 8.8033C6.68485 8.60804 7.00144 8.60804 7.1967 8.8033Z" fill="currentColor"/>
<path d="M3.5 5C3.77614 5 4 5.22386 4 5.5V7.5C4 7.77614 3.77614 8 3.5 8C3.22386 8 3 7.77614 3 7.5V5.5C3 5.22386 3.22386 5 3.5 5Z" fill="currentColor"/>
<path d="M3.5 9C3.77614 9 4 9.22386 4 9.5V12H6.5C6.77614 12 7 12.2239 7 12.5C7 12.7761 6.77614 13 6.5 13H3.5C3.22386 13 3 12.7761 3 12.5V9.5C3 9.22386 3.22386 9 3.5 9Z" fill="currentColor"/>
<path d="M8 12.5C8 12.2239 8.22386 12 8.5 12H10.5C10.7761 12 11 12.2239 11 12.5C11 12.7761 10.7761 13 10.5 13H8.5C8.22386 13 8 12.7761 8 12.5Z" fill="currentColor"/>"##,
};

/// `vcs/commit.svg` — the Commit… popup row icon.
pub static COMMIT: Icon = Icon {
    name: "gr-commit",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M8 10C9.10457 10 10 9.10457 10 8C10 6.89543 9.10457 6 8 6C6.89543 6 6 6.89543 6 8C6 9.10457 6.89543 10 8 10ZM10.9585 7.5C10.7205 6.08114 9.4865 5 8 5C6.5135 5 5.27952 6.08114 5.04148 7.5H0.5C0.223858 7.5 0 7.72386 0 8C0 8.27614 0.223858 8.5 0.5 8.5H5.04148C5.27952 9.91886 6.5135 11 8 11C9.4865 11 10.7205 9.91886 10.9585 8.5H15.5C15.7761 8.5 16 8.27614 16 8C16 7.72386 15.7761 7.5 15.5 7.5H10.9585Z" fill="currentColor"/>"##,
};

/// `actions/checked.svg` — menu checkmark.
pub static CHECK: Icon = Icon {
    name: "gr-check",
    view: 16.0,
    body: r##"<path d="M2.5 8.25L6 11.75L13.5 4.25" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"##,
};

/// `general/remove.svg` — the tool-window header's Hide (minus) button (g02-58).
pub static MINUS: Icon = Icon {
    name: "gr-minus",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M1 7.5C1 7.77614 1.22386 8 1.5 8L13.5 8C13.7761 8 14 7.77614 14 7.5C14 7.22386 13.7761 7 13.5 7L1.5 7C1.22386 7 1 7.22386 1 7.5Z" fill="currentColor"/>"##,
};

// ---------------------------------------------------------------------------
// W5 (commit panel + Local Changes, gaps G7/G8): glyphs vendored the same way.

/// `general/undo.svg` (icons.tsx:279) — the Rollback… toolbar button (g07 toolbar-button 3).
pub static UNDO: Icon = Icon {
    name: "gr-undo",
    view: 16.0,
    body: r##"<path d="M1.62632 9.66782C1.44286 9.87421 1.46145 10.1902 1.66785 10.3737C1.87424 10.5572 2.19027 10.5386 2.37373 10.3322L1.62632 9.66782ZM14 10.5C14 10.7761 14.2239 11 14.5 11C14.7761 11 15 10.7761 15 10.5H14ZM2 7.5C2 7.22386 1.77614 7 1.5 7C1.22386 7 1 7.22386 1 7.5H2ZM1.5 10.5H1V11H1.5V10.5ZM4.5 11C4.77614 11 5 10.7761 5 10.5C5 10.2239 4.77614 10 4.5 10V11ZM2.00003 10C2.37373 10.3322 2.37368 10.3322 2.37364 10.3323C2.37364 10.3323 2.37362 10.3323 2.37363 10.3323C2.37366 10.3323 2.37375 10.3322 2.37389 10.332C2.37419 10.3317 2.37473 10.3311 2.3755 10.3302C2.37705 10.3285 2.37955 10.3257 2.38299 10.3219C2.38987 10.3142 2.40049 10.3025 2.41472 10.287C2.44318 10.2558 2.48606 10.2094 2.54224 10.15C2.65466 10.0309 2.82016 9.85969 3.03001 9.65366C3.45029 9.24102 4.04545 8.69176 4.74568 8.14375C6.17384 7.02606 7.93178 6 9.50003 6V5C7.56827 5 5.57621 6.22394 4.12937 7.35625C3.39211 7.93324 2.76851 8.50898 2.32942 8.94009C2.10958 9.15594 1.93524 9.33626 1.81523 9.46333C1.75521 9.52688 1.70873 9.57717 1.67689 9.61197C1.66096 9.62938 1.6487 9.64292 1.64023 9.65231C1.63599 9.65701 1.6327 9.66068 1.63038 9.66327C1.62922 9.66457 1.6283 9.6656 1.62762 9.66636C1.62728 9.66674 1.627 9.66705 1.62679 9.66729C1.62668 9.66742 1.62656 9.66755 1.62651 9.66761C1.62641 9.66772 1.62632 9.66782 2.00003 10ZM9.50003 6C10.6625 6 11.5012 6.28919 12.1133 6.69727C12.7285 7.10745 13.1449 7.65792 13.4278 8.22361C13.7116 8.79125 13.856 9.36494 13.9287 9.80095C13.9648 10.0178 13.9827 10.1974 13.9915 10.3208C13.9959 10.3824 13.998 10.4298 13.9991 10.4605C13.9996 10.4759 13.9998 10.487 13.9999 10.4937C14 10.4971 14 10.4993 14 10.5003C14 10.5009 14 10.5011 14 10.5011C14 10.501 14 10.5009 14 10.5008C14 10.5007 14 10.5005 14 10.5004C14 10.5002 14 10.5 14.5 10.5C15 10.5 15 10.4997 15 10.4995C15 10.4993 15 10.499 15 10.4988C15 10.4983 15 10.4978 15 10.4971C15 10.4959 15 10.4943 15 10.4924C14.9999 10.4887 14.9999 10.4837 14.9998 10.4776C14.9996 10.4654 14.9992 10.4485 14.9985 10.4272C14.9971 10.3847 14.9943 10.3246 14.989 10.2495C14.9782 10.0995 14.9571 9.88848 14.9151 9.63655C14.8315 9.13506 14.6634 8.45875 14.3222 7.77639C13.9801 7.09208 13.459 6.39255 12.668 5.86523C11.8739 5.33581 10.8375 5 9.50003 5V6ZM1 7.5V10.5H2V7.5H1ZM1.5 11H4.5V10H1.5V11Z" fill="currentColor"/>"##,
};

/// `general/show.svg` (icons.tsx: eye) — the View Options button (g07 toolbar-button 6).
pub static SHOW: Icon = Icon {
    name: "gr-show",
    view: 16.0,
    body: r##"<circle cx="8" cy="8" r="2.5" stroke="currentColor"/>
<path d="M3.34803 11.4645C2.03281 10.5496 1.01443 9.31863 0.529751 8C1.01443 6.68137 2.03281 5.45039 3.34803 4.53545C4.71396 3.58524 6.36604 3 8 3C9.63396 3 11.286 3.58524 12.652 4.53545C13.9672 5.45039 14.9856 6.68137 15.4702 8C14.9856 9.31863 13.9672 10.5496 12.652 11.4645C11.286 12.4148 9.63396 13 8 13C6.36604 13 4.71396 12.4148 3.34803 11.4645Z" stroke="currentColor"/>"##,
};

/// `vcs/changelist.svg` (icons.tsx:445) — the New Changelist… button (g07 toolbar-button 4).
pub static CHANGELIST: Icon = Icon {
    name: "gr-changelist",
    view: 16.0,
    body: r##"<rect x="2.5" y="2.5" width="11" height="11" rx="1.5" stroke="currentColor"/>
<rect x="5" y="5" width="6" height="1" rx="0.5" fill="currentColor"/>
<rect x="5" y="7.5" width="6" height="1" rx="0.5" fill="currentColor"/>
<rect x="5" y="10" width="6" height="1" rx="0.5" fill="currentColor"/>"##,
};

/// `general/editorPreview.svg` (icons.tsx:242) — the Preview Diff toggle (g07 toolbar-button 7).
pub static EDITOR_PREVIEW: Icon = Icon {
    name: "gr-editor-preview",
    view: 16.0,
    body: r##"<rect x="1" y="3" width="5" height="1" rx="0.5" fill="currentColor"/>
<rect x="1" y="6" width="5" height="1" rx="0.5" fill="currentColor"/>
<rect x="1" y="9" width="5" height="1" rx="0.5" fill="currentColor"/>
<rect x="1" y="12" width="5" height="1" rx="0.5" fill="currentColor"/>
<path d="M8.5 4C8.5 3.17157 9.17157 2.5 10 2.5H13C13.8284 2.5 14.5 3.17157 14.5 4V12C14.5 12.8284 13.8284 13.5 13 13.5H10C9.17157 13.5 8.5 12.8284 8.5 12V4Z" stroke="currentColor"/>"##,
};

/// `status/warning.svg` (icons.tsx:351) — the failed-checks block (g08 [validation]).
pub static WARNING: Icon = Icon {
    name: "gr-warning",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M1.27603 10.8634L6.3028 1.98903C7.04977 0.670323 8.94893 0.670326 9.69589 1.98903L14.7227 10.8634C15.516 12.2639 14.5047 14 12.8956 14H3.10308C1.494 14 0.482737 12.2639 1.27603 10.8634Z" fill="currentColor"/>
<path d="M9 5C9 4.44772 8.55228 4 8 4C7.44772 4 7 4.44772 7 5V7.5C7 8.05229 7.44772 8.5 8 8.5C8.55229 8.5 9 8.05228 9 7.5L9 5Z" fill="white"/>
<path d="M8 12C8.55228 12 9 11.5523 9 11C9 10.4477 8.55228 10 8 10C7.44772 10 7 10.4477 7 11C7 11.5523 7.44772 12 8 12Z" fill="white"/>"##,
};

/// `general/hide.svg` — Options › Hide icon (g02-59).
pub static HIDE: Icon = Icon {
    name: "gr-hide",
    view: 16.0,
    body: r##"<path d="M2 8.5C1.72386 8.5 1.5 8.27614 1.5 8C1.5 7.72386 1.72386 7.5 2 7.5L2 8.5ZM14 7.5C14.2761 7.5 14.5 7.72386 14.5 8C14.5 8.27614 14.2761 8.5 14 8.5L14 7.5ZM2 7.5L14 7.5L14 8.5L2 8.5L2 7.5Z" fill="currentColor"/>"##,
};

/// `general/moreHorizontal.svg` (20×20 variant) — stripe "…" More Tool Windows (g02-50).
pub static MORE_HORIZONTAL: Icon = Icon {
    name: "gr-more-horizontal",
    view: 20.0,
    body: r##"<circle cx="3.5" cy="10" r="1.5" fill="currentColor"/>
<circle cx="10" cy="10" r="1.5" fill="currentColor"/>
<circle cx="16.5" cy="10" r="1.5" fill="currentColor"/>"##,
};

/// `openidea/vcs/currentBranch.svg` — the current branch marker in the popup (BranchRowView,
/// g03-14). The reference keeps its fixed accent (not grey), so the body stays verbatim.
pub static CURRENT_BRANCH: Icon = Icon {
    name: "gr-current-branch",
    view: 16.0,
    body: r##"<path d="M8.6 2.5H13.5V7.4L7.4 13.5C7.01 13.89 6.38 13.89 5.99 13.5L2.5 10.01C2.11 9.62 2.11 8.99 2.5 8.6L8.6 2.5Z" stroke="#F2C55C" stroke-linejoin="round"/>
<circle cx="11" cy="5" r="1" fill="#F2C55C"/>"##,
};

/// `toolwindows/project@20x20.svg` — the Project stripe/header icon (g02-62).
pub static TW_PROJECT: Icon = Icon {
    name: "gr-tw-project",
    view: 20.0,
    body: r##"<path d="M10.5199 5.57617L10.7285 5.75H11H17C17.6904 5.75 18.25 6.30964 18.25 7V15.1667C18.25 16.0671 17.553 16.75 16.75 16.75H3.25C2.44705 16.75 1.75 16.0671 1.75 15.1667V4.83333C1.75 3.93294 2.44705 3.25 3.25 3.25H7.63795C7.69643 3.25 7.75307 3.2705 7.798 3.30794L10.5199 5.57617Z" stroke="currentColor" stroke-width="1.5"/>"##,
};

/// `toolwindows/commit@20x20.svg` — Commit.
pub static TW_COMMIT: Icon = Icon {
    name: "gr-tw-commit",
    view: 20.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M19.25 9.25C19.6642 9.25 20 9.58579 20 10C20 10.4142 19.6642 10.75 19.25 10.75L13.9298 10.75C13.5787 12.6006 11.9528 14 10 14C8.04721 14 6.42125 12.6006 6.0702 10.75L0.75 10.75C0.335787 10.75 -1.92951e-07 10.4142 -1.74846e-07 10C-1.5674e-07 9.58579 0.335787 9.25 0.75 9.25L6.0702 9.25C6.42125 7.39935 8.04721 6 10 6C11.9528 6 13.5787 7.39935 13.9298 9.25L19.25 9.25ZM10 12.5C11.3807 12.5 12.5 11.3807 12.5 10C12.5 8.61929 11.3807 7.5 10 7.5C8.61929 7.5 7.5 8.61929 7.5 10C7.5 11.3807 8.61929 12.5 10 12.5Z" fill="currentColor"/>"##,
};

/// `toolwindows/vcs@20x20.svg` — the Git tool window.
pub static TW_GIT: Icon = Icon {
    name: "gr-tw-git",
    view: 20.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M7.5 4.5C7.5 5.60457 6.60457 6.5 5.5 6.5C4.39543 6.5 3.5 5.60457 3.5 4.5C3.5 3.39543 4.39543 2.5 5.5 2.5C6.60457 2.5 7.5 3.39543 7.5 4.5ZM9 4.5C9 6.17556 7.82259 7.57612 6.25 7.91946L6.25 13.25H9.5C10.2092 13.25 10.7035 13.2496 11.0904 13.2232C11.4706 13.1973 11.692 13.1487 11.861 13.0787C12.4124 12.8504 12.8504 12.4124 13.0787 11.861C13.1487 11.692 13.1973 11.4706 13.2232 11.0904C13.244 10.7848 13.2487 10.4121 13.2497 9.91939C11.6773 9.57594 10.5 8.17546 10.5 6.5C10.5 4.567 12.067 3 14 3C15.933 3 17.5 4.567 17.5 6.5C17.5 8.17565 16.3225 9.57626 14.7498 9.91951C14.7488 10.4185 14.7439 10.8379 14.7197 11.1925C14.6886 11.6491 14.6229 12.0528 14.4645 12.4351C14.0839 13.3539 13.3539 14.0839 12.4351 14.4645C12.0528 14.6229 11.6491 14.6886 11.1925 14.7197C10.7485 14.75 10.203 14.75 9.52664 14.75H9.5H6.25V18C6.25 18.4142 5.91421 18.75 5.5 18.75C5.08579 18.75 4.75 18.4142 4.75 18L4.75 7.91946C3.17741 7.57612 2 6.17556 2 4.5C2 2.567 3.567 1 5.5 1C7.433 1 9 2.567 9 4.5ZM16 6.5C16 7.60457 15.1046 8.5 14 8.5C12.8954 8.5 12 7.60457 12 6.5C12 5.39543 12.8954 4.5 14 4.5C15.1046 4.5 16 5.39543 16 6.5Z" fill="currentColor"/>"##,
};

/// `toolwindows/notifications@20x20.svg` — the bell (g02-62).
pub static TW_NOTIFICATIONS: Icon = Icon {
    name: "gr-tw-notifications",
    view: 20.0,
    body: r##"<path d="M8.67717 17.5625H11.3229C11.2515 17.7305 11.148 17.8849 11.0165 18.0164C10.7469 18.286 10.3813 18.4375 10 18.4375C9.61878 18.4375 9.25315 18.286 8.98358 18.0164C8.85202 17.8849 8.74859 17.7305 8.67717 17.5625Z" stroke="currentColor" stroke-width="1.12498"/>
<path d="M4.67081 10.3354C4.72288 10.2313 4.74999 10.1164 4.74999 10V7C4.74999 4.97056 5.52681 3.69096 6.52723 2.90116C7.55609 2.08891 8.8818 1.75 9.99999 1.75C11.1182 1.75 12.4439 2.08891 13.4728 2.90116C14.4732 3.69096 15.25 4.97056 15.25 7V10C15.25 10.1164 15.2771 10.2313 15.3292 10.3354L17.4648 14.6067C17.6126 14.9023 17.3977 15.25 17.0672 15.25H2.93274C2.6023 15.25 2.38739 14.9023 2.53516 14.6067L4.67081 10.3354Z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/>"##,
};

// ---------------------------------------------------------------------------
// W3 (project tree, gap G4): toolbar / menu glyphs, vendored the same way —
// monochrome bodies drive off the element ink (currentColor).

/// `general/locate.svg` — "Select Opened File" (icons.tsx:266, HeaderActions.tsx:47).
pub static LOCATE: Icon = Icon {
    name: "gr-locate",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M8.5 5V2.02054C11.4149 2.26101 13.739 4.5851 13.9795 7.5H11C10.7239 7.5 10.5 7.72386 10.5 8C10.5 8.27614 10.7239 8.5 11 8.5H13.9795C13.739 11.4149 11.4149 13.739 8.5 13.9795V11C8.5 10.7239 8.27614 10.5 8 10.5C7.72386 10.5 7.5 10.7239 7.5 11V13.9795C4.5851 13.739 2.26101 11.4149 2.02054 8.5H5C5.27614 8.5 5.5 8.27614 5.5 8C5.5 7.72386 5.27614 7.5 5 7.5H2.02054C2.26101 4.5851 4.5851 2.26101 7.5 2.02054V5C7.5 5.27614 7.72386 5.5 8 5.5C8.27614 5.5 8.5 5.27614 8.5 5ZM1 8C1 4.13401 4.13401 1 8 1C11.866 1 15 4.13401 15 8C15 11.866 11.866 15 8 15C4.13401 15 1 11.866 1 8Z" fill="currentColor"/>"##,
};

/// `general/expandAll.svg` — "Expand All" (icons.tsx:265).
pub static EXPAND_ALL: Icon = Icon {
    name: "gr-expand-all",
    view: 16.0,
    body: r##"<path d="M4.5 5.5L8 2L11.5 5.5" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/><path d="M4.5 10.5L8 14L11.5 10.5" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/>"##,
};

/// `general/collapseAll.svg` — "Collapse All" (icons.tsx:264).
pub static COLLAPSE_ALL: Icon = Icon {
    name: "gr-collapse-all",
    view: 16.0,
    body: r##"<path d="M4.5 2.5L8 6L11.5 2.5" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/><path d="M4.5 13.5L8 10L11.5 13.5" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/>"##,
};

/// `general/cut.svg` — Cut (icons.tsx:272).
pub static CUT: Icon = Icon {
    name: "gr-cut",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M7 4.5C7 5.42236 6.5005 6.22805 5.75725 6.66134L7.62202 7.45497L13.3045 5.03983C13.5586 4.93182 13.8522 5.05029 13.9602 5.30443C14.0682 5.55857 13.9498 5.85215 13.6956 5.96017L8.89943 7.99862L13.6956 10.0398C13.9498 10.1478 14.0682 10.4414 13.9602 10.6956C13.8522 10.9497 13.5586 11.0682 13.3045 10.9602L7.62176 8.54165L5.75271 9.33603C6.49847 9.76867 7 10.5758 7 11.5C7 12.8807 5.88071 14 4.5 14C3.11929 14 2 12.8807 2 11.5C2 10.4975 2.59009 9.63278 3.44189 9.2343L3.44092 9.232L6.34435 7.998L3.65731 6.85442C2.69121 6.50859 2 5.58501 2 4.5C2 3.11929 3.11929 2 4.5 2C5.88071 2 7 3.11929 7 4.5ZM6 4.5C6 5.32843 5.32843 6 4.5 6C4.33031 6 4.16721 5.97182 4.01511 5.9199L3.8141 5.83435C3.33064 5.58533 3 5.08128 3 4.5C3 3.67157 3.67157 3 4.5 3C5.32843 3 6 3.67157 6 4.5ZM6 11.5C6 12.3284 5.32843 13 4.5 13C3.67157 13 3 12.3284 3 11.5C3 10.6716 3.67157 10 4.5 10C5.32843 10 6 10.6716 6 11.5Z" fill="currentColor"/>"##,
};

/// `general/paste.svg` — Paste (icons.tsx:271).
pub static PASTE: Icon = Icon {
    name: "gr-paste",
    view: 16.0,
    body: r##"<path d="M5.5 6C5.22386 6 5 6.22386 5 6.5C5 6.77614 5.22386 7 5.5 7H10.5C10.7761 7 11 6.77614 11 6.5C11 6.22386 10.7761 6 10.5 6H5.5Z" fill="currentColor"/><path d="M5 8.5C5 8.22386 5.22386 8 5.5 8H10.5C10.7761 8 11 8.22386 11 8.5C11 8.77614 10.7761 9 10.5 9H5.5C5.22386 9 5 8.77614 5 8.5Z" fill="currentColor"/><path d="M5.5 10C5.22386 10 5 10.2239 5 10.5C5 10.7761 5.22386 11 5.5 11H10.5C10.7761 11 11 10.7761 11 10.5C11 10.2239 10.7761 10 10.5 10H5.5Z" fill="currentColor"/><path fill-rule="evenodd" clip-rule="evenodd" d="M12 2H10.9146C10.7087 1.4174 10.1531 1 9.5 1H6.5C5.84689 1 5.29127 1.4174 5.08535 2H4C2.89543 2 2 2.89543 2 4V13C2 14.1046 2.89543 15 4 15H12C13.1046 15 14 14.1046 14 13V4C14 2.89543 13.1046 2 12 2ZM4 3H5.08535C5.29127 3.5826 5.84689 4 6.5 4H9.5C10.1531 4 10.7087 3.5826 10.9146 3H12C12.5523 3 13 3.44772 13 4V13C13 13.5523 12.5523 14 12 14H4C3.44772 14 3 13.5523 3 13V4C3 3.44772 3.44772 3 4 3ZM6.5 2C6.22386 2 6 2.22386 6 2.5C6 2.77614 6.22386 3 6.5 3H9.5C9.77614 3 10 2.77614 10 2.5C10 2.22386 9.77614 2 9.5 2H6.5Z" fill="currentColor"/>"##,
};

/// `general/search.svg` — Find in Files… / speed-search chip (icons.tsx:219).
pub static SEARCH: Icon = Icon {
    name: "gr-search",
    view: 16.0,
    body: r##"<circle cx="7" cy="7" r="4.5" stroke="currentColor"/><path d="M10.1992 10.2002L13.4992 13.4961" stroke="currentColor" stroke-linecap="round"/>"##,
};

/// `general/refresh.svg` — "Reload from Disk" (icons.tsx:230).
pub static REFRESH: Icon = Icon {
    name: "gr-refresh",
    view: 16.0,
    body: r##"<path d="M2.5 9V8C2.5 4.96243 4.96243 2.5 8 2.5C9.10679 2.5 10.1372 2.82692 11 3.38947" stroke="currentColor" stroke-linecap="round"/><path d="M5 12.6105C5.86278 13.1731 6.89321 13.5 8 13.5C11.0376 13.5 13.5 11.0376 13.5 8V7" stroke="currentColor" stroke-linecap="round"/><path d="M0.49997 7.50027L2.5 9.5L4.49998 7.50023" stroke="currentColor" stroke-linecap="round"/><path d="M11.5 8.49982L13.5 6.5L15.5 8.49982" stroke="currentColor" stroke-linecap="round"/>"##,
};

/// `general/listFiles.svg` — the "list" icon (icons.tsx:283; drag ghost for many items).
pub static LIST_FILES: Icon = Icon {
    name: "gr-list-files",
    view: 16.0,
    body: r##"<rect x="2.5" y="1.5" width="11" height="13" rx="1.5" stroke="currentColor"/><rect x="5" y="5" width="6" height="1" rx="0.5" fill="currentColor"/><rect x="5" y="7.5" width="6" height="1" rx="0.5" fill="currentColor"/><rect x="5" y="10" width="6" height="1" rx="0.5" fill="currentColor"/>"##,
};

/// `general/delete.svg` — the "trash" icon (icons.tsx:273; project.delete title icon).
pub static TRASH: Icon = Icon {
    name: "gr-trash",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M7 2H9C9.55228 2 10 2.44772 10 3H6C6 2.44772 6.44772 2 7 2ZM5 3C5 1.89543 5.89543 1 7 1H9C10.1046 1 11 1.89543 11 3H13C13.5523 3 14 3.44772 14 4V5V6H13V13C13 14.1046 12.1046 15 11 15H5C3.89543 15 3 14.1046 3 13V6H2V5V4C2 3.44772 2.44772 3 3 3H5ZM11 4H10H6H5H3V5H4H12H13V4H11ZM4 6H12V13C12 13.5523 11.5523 14 11 14H5C4.44772 14 4 13.5523 4 13V6ZM6.5 7C6.22386 7 6 7.22386 6 7.5V11.5C6 11.7761 6.22386 12 6.5 12C6.77614 12 7 11.7761 7 11.5V7.5C7 7.22386 6.77614 7 6.5 7ZM9 7.5C9 7.22386 9.22386 7 9.5 7C9.77614 7 10 7.22386 10 7.5V11.5C10 11.7761 9.77614 12 9.5 12C9.22386 12 9 11.7761 9 11.5V7.5Z" fill="currentColor"/>"##,
};

/// `vcs/diff.svg` — the "diff" icon (icons.tsx:429; Compare rows).
pub static DIFF: Icon = Icon {
    name: "gr-diff",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M5.85355 8.14645C5.65829 7.95118 5.34171 7.95118 5.14645 8.14645C4.95118 8.34171 4.95118 8.65829 5.14645 8.85355L7.29289 11H0.5C0.223858 11 0 11.2239 0 11.5C0 11.7761 0.223858 12 0.5 12H7.29289L5.14645 14.1464C4.95118 14.3417 4.95118 14.6583 5.14645 14.8536C5.34171 15.0488 5.65829 15.0488 5.85355 14.8536L8.85355 11.8536L9.20711 11.5L8.85355 11.1464L5.85355 8.14645Z" fill="currentColor"/><path fill-rule="evenodd" clip-rule="evenodd" d="M10.1464 1.14645C10.3417 0.951185 10.6583 0.951185 10.8536 1.14645C11.0488 1.34171 11.0488 1.65829 10.8536 1.85355L8.70711 4H15.5C15.7761 4 16 4.22386 16 4.5C16 4.77614 15.7761 5 15.5 5H8.70711L10.8536 7.14645C11.0488 7.34171 11.0488 7.65829 10.8536 7.85355C10.6583 8.04882 10.3417 8.04882 10.1464 7.85355L7.14645 4.85355L6.79289 4.5L7.14645 4.14645L10.1464 1.14645Z" fill="currentColor"/>"##,
};

/// `image/fitContent.svg` — the "maximize" icon (icons.tsx:244; Options — Maximize).
pub static FIT_CONTENT: Icon = Icon {
    name: "gr-fit-content",
    view: 16.0,
    body: r##"<rect x="11" y="7" width="1" height="4" rx="0.5" fill="currentColor"/><rect x="12" y="10" width="1" height="4" rx="0.5" transform="rotate(90 12 10)" fill="currentColor"/><rect x="4" y="5" width="1" height="4" rx="0.5" fill="currentColor"/><rect x="8" y="5" width="1" height="4" rx="0.5" transform="rotate(90 8 5)" fill="currentColor"/><rect x="1.5" y="2.5" width="13" height="11" rx="1.5" stroke="currentColor"/>"##,
};

/// `general/openInToolWindow.svg` — the "minimize" icon (icons.tsx:249; Restore Size).
pub static OPEN_IN_TOOL_WINDOW: Icon = Icon {
    name: "gr-open-in-tool-window",
    view: 16.0,
    body: r##"<path d="M9 7L5.5 10.5" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/><path d="M8.5 10.5L5.5 10.5L5.5 7.5" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/><rect x="2.5" y="2.5" width="11" height="11" rx="1.5" stroke="currentColor"/>"##,
};

/// `toolwindows/terminal.svg` — Open In — Terminal (icons.tsx:345; hidden row, kept for parity).
pub static TERMINAL: Icon = Icon {
    name: "gr-terminal",
    view: 16.0,
    body: r##"<rect x="1.5" y="2.5" width="13" height="11" rx="1.5" stroke="currentColor"/><path d="M7.5 10.5L10.5 10.5" stroke="currentColor" stroke-linecap="round"/><path d="M4.5 9.5L6.5 7.5L4.5 5.5" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/>"##,
};

// ---------------------------------------------------------------------------
// W6 (G10) diff toolbar glyphs — verbatim from src/ui/expui (icons.tsx:260-283, 278, 430).
// ---------------------------------------------------------------------------

/// `general/up.svg` — "arrow-up", Previous Difference (DiffEditor.tsx:1046).
pub static ARROW_UP: Icon = Icon {
    name: "gr-arrow-up",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M12.3536 6.34645C12.5488 6.54171 12.5488 6.85829 12.3536 7.05355C12.1583 7.24882 11.8417 7.24882 11.6464 7.05355L8.5 3.9071L8.5 13.5071C8.5 13.7832 8.27614 14.0071 8 14.0071C7.72386 14.0071 7.5 13.7832 7.5 13.5071L7.5 3.90711L4.35355 7.05355C4.15829 7.24882 3.84171 7.24882 3.64645 7.05355C3.45118 6.85829 3.45118 6.54171 3.64645 6.34645L7.64645 2.34644L8 1.99289L8.35355 2.34644L12.3536 6.34645Z" fill="currentColor"/>"##,
};

/// `general/down.svg` — "arrow-down", Next Difference (DiffEditor.tsx:1053).
pub static ARROW_DOWN: Icon = Icon {
    name: "gr-arrow-down",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M12.3536 9.65355C12.5488 9.45829 12.5488 9.14171 12.3536 8.94645C12.1583 8.75118 11.8417 8.75118 11.6464 8.94645L8.5 12.0929L8.5 2.5C8.5 2.22386 8.27614 2 8 2C7.72386 2 7.5 2.22386 7.5 2.5L7.5 12.0929L4.35355 8.94645C4.15829 8.75118 3.84171 8.75118 3.64645 8.94645C3.45118 9.14171 3.45118 9.45829 3.64645 9.65355L7.64645 13.6536L8 14.0071L8.35355 13.6536L12.3536 9.65355Z" fill="currentColor"/>"##,
};

/// `general/splitVertically.svg` — "split", Side-by-side Viewer (DiffEditor.tsx:1070).
pub static SPLIT: Icon = Icon {
    name: "gr-split",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M8.5 3H12C12.5523 3 13 3.44772 13 4V12C13 12.5523 12.5523 13 12 13H8.5V3ZM7.5 2H8.5H12C13.1046 2 14 2.89543 14 4V12C14 13.1046 13.1046 14 12 14H8.5H7.5H4C2.89543 14 2 13.1046 2 12V4C2 2.89543 2.89543 2 4 2H7.5ZM7.5 13H4C3.44772 13 3 12.5523 3 12V4C3 3.44772 3.44772 3 4 3H7.5V13Z" fill="currentColor"/>"##,
};

/// `general/locked.svg` — "lock", Synchronize Scrolling (DiffEditor.tsx:1107).
pub static LOCK: Icon = Icon {
    name: "gr-lock",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M5 5C5 3.34315 6.34315 2 8 2C9.65685 2 11 3.34315 11 5V6C12.1046 6 13 6.89543 13 8V12C13 13.1046 12.1046 14 11 14H5C3.89543 14 3 13.1046 3 12V8C3 6.89543 3.89543 6 5 6V5ZM10 5V6H6V5C6 3.89543 6.89543 3 8 3C9.10457 3 10 3.89543 10 5ZM5 7C4.44772 7 4 7.44772 4 8V12C4 12.5523 4.44772 13 5 13H11C11.5523 13 12 12.5523 12 12V8C12 7.44772 11.5523 7 11 7H5ZM8 8.5C7.72386 8.5 7.5 8.72386 7.5 9V11C7.5 11.2761 7.72386 11.5 8 11.5C8.27614 11.5 8.5 11.2761 8.5 11V9C8.5 8.72386 8.27614 8.5 8 8.5Z" fill="currentColor"/>"##,
};

/// `vcs/revert.svg` — "revert", Revert Change (DiffEditor.tsx:1118).
pub static REVERT: Icon = Icon {
    name: "gr-revert",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M5.85363 1.85355C6.04889 1.65829 6.04889 1.34171 5.85363 1.14645C5.65837 0.951184 5.34178 0.951184 5.14652 1.14645L1.64652 4.64645L1.29297 5L1.64652 5.35355L5.14652 8.85355C5.34178 9.04882 5.65837 9.04882 5.85363 8.85355C6.04889 8.65829 6.04889 8.34171 5.85363 8.14645L3.20718 5.5H10.5001C12.4331 5.5 14.0001 7.067 14.0001 9C14.0001 10.933 12.4331 12.5 10.5001 12.5H5.50008C5.22393 12.5 5.00008 12.7239 5.00008 13C5.00008 13.2761 5.22393 13.5 5.50008 13.5H10.5001C12.9854 13.5 15.0001 11.4853 15.0001 9C15.0001 6.51472 12.9854 4.5 10.5001 4.5H3.20718L5.85363 1.85355Z" fill="currentColor"/>"##,
};

/// `openidea/general/unlocked.svg` — "unlock": the status bar's WRITABLE state glyph
/// (StatusItems.tsx:387 `Icon name={meta.readOnly ? "lock" : "unlock"}`); path copied from
/// the reference asset verbatim.
pub static UNLOCK: Icon = Icon {
    name: "gr-unlock",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M6 4C6 2.89543 6.89543 2 8 2C9.10457 2 10 2.89543 10 4H11C11 2.34315 9.65685 1 8 1C6.34315 1 5 2.34315 5 4V6C3.89543 6 3 6.89543 3 8V12C3 13.1046 3.89543 14 5 14H11C12.1046 14 13 13.1046 13 12V8C13 6.89543 12.1046 6 11 6H6V4ZM5 7C4.44772 7 4 7.44772 4 8V12C4 12.5523 4.44772 13 5 13H11C11.5523 13 12 12.5523 12 12V8C12 7.44772 11.5523 7 11 7H5ZM8 8.5C7.72386 8.5 7.5 8.72386 7.5 9V11C7.5 11.2761 7.72386 11.5 8 11.5C8.27614 11.5 8.5 11.2761 8.5 11V9C8.5 8.72386 8.27614 8.5 8 8.5Z" fill="currentColor"/>"##,
};

/// The balloon level icons (Feedback.tsx:135 LEVEL_ICON: info/warning/error/check). The
/// shape is the reference's own artwork path data; the shell tints it through
/// `.level-${level}` — var(--info)/--warning/--danger, Feedback.module.css:131-145 — where
/// the reference bakes the accent colour into the SVG (same visual result, NOTE in coverage).
/// Geometry: `status/info.svg` — circle r=7 + stem + dot.
pub static STATUS_INFO: Icon = Icon {
    name: "gr-status-info",
    view: 16.0,
    body: r##"<circle cx="8" cy="8" r="7" fill="currentColor"/><path d="M7 11C7 11.5523 7.44772 12 8 12C8.55228 12 9 11.5523 9 11L9 8.5C9 7.94771 8.55228 7.5 8 7.5C7.44771 7.5 7 7.94772 7 8.5L7 11Z" fill="#fff"/><path d="M8 4C7.44771 4 7 4.44772 7 5C7 5.55228 7.44771 6 8 6C8.55228 6 9 5.55228 9 5C9 4.44772 8.55228 4 8 4Z" fill="#fff"/>"##,
};

/// Geometry: `status/error.svg` — filled circle r=7 + white exclamation.
pub static STATUS_ERROR: Icon = Icon {
    name: "gr-status-error",
    view: 16.0,
    body: r##"<circle cx="8" cy="8" r="7" fill="currentColor"/><path d="M9 5C9 4.44772 8.55228 4 8 4C7.44772 4 7 4.44772 7 5V7.5C7 8.05229 7.44772 8.5 8 8.5C8.55229 8.5 9 8.05228 9 7.5L9 5Z" fill="#fff"/><path d="M8 12C8.55228 12 9 11.5523 9 11C9 10.4477 8.55228 10 8 10C7.44772 10 7 10.4477 7 11C7 11.5523 7.44772 12 8 12Z" fill="#fff"/>"##,
};

/// Geometry: `status/warning.svg` — rounded triangle + white exclamation.
pub static STATUS_WARNING: Icon = Icon {
    name: "gr-status-warning",
    view: 16.0,
    body: r##"<path fill-rule="evenodd" clip-rule="evenodd" d="M1.27603 10.8634L6.3028 1.98903C7.04977 0.670323 8.94893 0.670326 9.69589 1.98903L14.7227 10.8634C15.516 12.2639 14.5047 14 12.8956 14H3.10308C1.494 14 0.482737 12.2639 1.27603 10.8634Z" fill="currentColor"/><path d="M9 5C9 4.44772 8.55228 4 8 4C7.44772 4 7 4.44772 7 5V7.5C7 8.05229 7.44772 8.5 8 8.5C8.55229 8.5 9 8.05228 9 7.5L9 5Z" fill="#fff"/><path d="M8 12C8.55228 12 9 11.5523 9 11C9 10.4477 8.55228 10 8 10C7.44772 10 7 10.4477 7 11C7 11.5523 7.44772 12 8 12Z" fill="#fff"/>"##,
};

/// Geometry: `run/stop.svg` — the rounded square of the task Cancel control
/// (StatusBar.tsx:78,84 `IconButton icon="stop"`).
pub static STOP: Icon = Icon {
    name: "gr-stop",
    view: 16.0,
    body: r##"<rect x="2.5" y="2.5" width="11" height="11" rx="1.5" fill="none" stroke="currentColor" stroke-width="1"/>"##,
};

/// `openidea/vcs/favorite.svg` (icons.tsx:447 "star") — hotfix-3b: the Branches popup's
/// favorite rows. The reference bakes #FFAF0F/#F2C55C into the light/dark SVGs; the shell
/// tints through currentColor (same precedent as the balloon level icons above).
pub static STAR: Icon = Icon {
    name: "gr-star",
    view: 16.0,
    body: r##"<path d="M8 2.6L9.5 6L13.2 6.4L10.4 8.9L11.2 12.5L8 10.6L4.8 12.5L5.6 8.9L2.8 6.4L6.5 6z" fill="currentColor" stroke="currentColor" stroke-width="2.2" stroke-linejoin="round"/>"##,
};

/// `openidea/vcs/notFavorite.svg` (icons.tsx:448 "star-outline") — the empty star the
/// reference shows on non-favorite rows (revealed on hover; the shell keeps it always
/// visible, declared deviation in v5-log 3b).
pub static STAR_OUTLINE: Icon = Icon {
    name: "gr-star-outline",
    view: 16.0,
    body: r##"<path d="M8 2.6L9.5 6L13.2 6.4L10.4 8.9L11.2 12.5L8 10.6L4.8 12.5L5.6 8.9L2.8 6.4L6.5 6z" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/>"##,
};

/// `openidea/vcs/tag.svg` (icons.tsx:449 "tag") — the popup's tag rows.
pub static TAG: Icon = Icon {
    name: "gr-tag",
    view: 16.0,
    body: r##"<path d="M2.5 2.5H7.59L13.5 8.41L8.41 13.5L2.5 7.59V2.5Z" stroke="currentColor" stroke-linejoin="round"/><circle cx="5.5" cy="5.5" r="1" fill="currentColor"/>"##,
};
