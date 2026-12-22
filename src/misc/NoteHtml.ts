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

import DOMPurify from "dompurify";

// Notes can be written by someone else, as entries can be shared. These are what the editors make, and nothing that could
// ask for something, load something or look like a part of the app.
const allowedTags =
    "a b blockquote br caption code col colgroup dd del div dl dt em font h1 h2 h3 h4 h5 h6 hr i img input ins kbd li mark ol p pre q s samp small span strike strong sub sup table tbody td tfoot th thead tr u ul".split(
        " "
    );

const allowedAttributes =
    "align alt border cellpadding cellspacing checked color colspan disabled face height href rowspan size src start style title type valign width".split(
        " "
    );

const allowedStyles = new Set(
    "background-color border-bottom-color border-bottom-style border-bottom-width border-collapse border-left-color border-left-style border-left-width border-right-color border-right-style border-right-width border-top-color border-top-style border-top-width color font-family font-size font-style font-weight height list-style-type margin-left text-align text-decoration-line vertical-align width".split(
        " "
    )
);

/** The addresses that can be opened from a note. */
const linkPattern = /^(?:https?|mailto):/i;

/** The images are inside the note. One loaded from elsewhere would tell when and where the note is read. */
const imagePattern = /^data:image\/(?:bmp|gif|jpeg|png|webp);/i;

/**
 * Leaves only the allowed styles.
 * @param style The value of a style attribute.
 * @returns The allowed part of it.
 */
const cleanStyle = (style: string) => {
    const { style: parsed } = document.createElement("span");
    parsed.cssText = style;
    return Array.from(parsed)
        .filter(name => allowedStyles.has(name))
        .map(name => `${name}: ${parsed.getPropertyValue(name)};`)
        .join(" ");
};

// Its own instance, so that the hooks don't affect anything else
const purify = DOMPurify(window);

purify.addHook("uponSanitizeAttribute", (_, data) => {
    if (data.attrName === "style") {
        data.attrValue = cleanStyle(data.attrValue);
        data.keepAttr = data.attrValue !== "";
    } else if (data.attrName === "href") {
        data.keepAttr = linkPattern.test(data.attrValue);
    } else if (data.attrName === "src") {
        data.keepAttr = imagePattern.test(data.attrValue);
    }
});

purify.addHook("afterSanitizeAttributes", element => {
    // Markdown has task lists, but nothing can be typed into a note
    if (element.nodeName === "INPUT") {
        if (element.getAttribute("type")?.toLowerCase() === "checkbox") {
            element.setAttribute("disabled", "");
        } else {
            element.remove();
        }
    }
});

/**
 * Removes everything from the HTML of a note that isn't formatted text, images inside the note, or links.
 * @param html The HTML of the note.
 * @returns HTML that is safe to display.
 */
const cleanNoteHtml = (html: string) =>
    purify.sanitize(html, {
        ALLOWED_TAGS: allowedTags,
        ALLOWED_ATTR: allowedAttributes,
        ALLOW_ARIA_ATTR: false,
        ALLOW_DATA_ATTR: false,
    });

export { cleanNoteHtml, linkPattern };
