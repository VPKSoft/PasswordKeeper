/*
MIT License

Copyright (c) 2026 Petteri Kautonen

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
*/

import { open } from "@tauri-apps/plugin-shell";
import parse from "html-react-parser";
import * as React from "react";
import { cleanNoteHtml, linkPattern } from "../../misc/NoteHtml";
import type { CommonProps } from "../Types";

/**
 * The props for the {@link NoteView} component.
 */
type NoteViewProps = {
    /** The HTML of the note. It doesn't need to be safe. */
    html?: string;
} & CommonProps;

/**
 * A component to display the HTML of a note. The note can't draw outside of its area, and its links open in the browser.
 * @param param0 The component props: {@link NoteViewProps}.
 * @returns A component.
 */
const NoteView = ({
    className, //
    html,
}: NoteViewProps) => {
    const content = React.useMemo(() => (html ? parse(cleanNoteHtml(html)) : null), [html]);

    return (
        // Only the links are interactive. Using them with the keyboard also ends up here as a click
        <div className={className} style={noteStyle} onClick={onLinkClick} onAuxClick={onLinkClick}>
            {content}
        </div>
    );
};

const noteStyle: React.CSSProperties = { contain: "paint" };

/**
 * Opens a clicked link in the browser instead of the window of the app.
 * @param e The mouse event of anything in the note.
 */
const onLinkClick = (e: React.MouseEvent) => {
    const link = e.target instanceof Element ? e.target.closest("a") : null;
    if (!link) {
        return;
    }
    e.preventDefault();
    // The right button opens a menu
    if (e.button !== 2 && linkPattern.test(link.href)) {
        // The address may still be invalid
        open(link.href).catch(() => undefined);
    }
};

export { NoteView };
