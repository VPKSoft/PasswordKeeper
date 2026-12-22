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

import { Html5QrcodeShim } from "html5-qrcode/esm/code-decoder";
import { BaseLoggger, Html5QrcodeSupportedFormats } from "html5-qrcode/esm/core";

/** An area of an image in pixels. */
type Area = {
    /** The left edge of the area. */
    x: number;
    /** The top edge of the area. */
    y: number;
    /** The width of the area. */
    width: number;
    /** The height of the area. */
    height: number;
};

/** The longest side of an area given to the decoder. Larger areas are scaled down to this. */
const maxDecodeSize = 2000;
/** The size to which the parts of the image are scaled. */
const partDecodeSize = 800;
/** The parts of the image are enlarged at most this many times. */
const maxEnlargement = 3;
/** The side of the smallest part of the image to search separately. */
const minPartSize = 150;
/** The parts are this many times smaller in each round. A smaller value finds more, but takes longer. */
const partSizeStep = 1.5;
/** The width of the white margin added around an area, as a QR code needs a margin to be found. */
const margin = 40;
/** The user interface gets to update after decoding for this many milliseconds. */
const maxBlockingTime = 50;

/**
 * Reads a QR code from an image, which may also have other content, such as a screenshot or a photo.
 *
 * The decoder reads only one QR code of an image, and fails if something else looks like the corners of a QR code.
 * So in addition to the entire image, overlapping parts of it are searched, from the largest to the smallest.
 * @param file The image file.
 * @param isWanted Tells if the text of a QR code is what is being looked for. The search goes on after other codes.
 * @param isCancelled Tells if the result is no longer needed, which ends the search.
 * @returns The text of the first wanted QR code, or if there are none, of the first QR code found. `undefined` if no QR code was found.
 * @throws An error if the file can not be opened as an image.
 */
const readQrCode = async (
    file: File,
    isWanted: (text: string) => boolean,
    isCancelled: () => boolean = () => false
): Promise<string | undefined> => {
    const url = URL.createObjectURL(file);
    try {
        const image = await loadImage(url);

        const decoder = new Html5QrcodeShim([Html5QrcodeSupportedFormats.QR_CODE], true, false, new BaseLoggger(false));
        const canvas = document.createElement("canvas");
        let otherText: string | undefined;
        let blockedSince = performance.now();

        for (const area of getAreas(image.naturalWidth, image.naturalHeight)) {
            if (performance.now() - blockedSince > maxBlockingTime) {
                await new Promise(resolve => setTimeout(resolve));
                blockedSince = performance.now();
            }

            if (isCancelled()) {
                return undefined;
            }

            drawArea(canvas, image, area);
            try {
                const { text } = await decoder.decodeRobustlyAsync(canvas);
                if (isWanted(text)) {
                    return text;
                }
                otherText ??= text;
            } catch {
                // There is no readable QR code in this area.
            }
        }

        return otherText;
    } finally {
        URL.revokeObjectURL(url);
    }
};

/**
 * Loads an image. `HTMLImageElement.decode` isn't used, as it may wait until the window is drawn.
 * @param url The URL of the image.
 * @returns The loaded image.
 * @throws An error if the image can not be opened.
 */
const loadImage = (url: string): Promise<HTMLImageElement> =>
    new Promise((resolve, reject) => {
        const image = new Image();
        image.onload = () => resolve(image);
        image.onerror = () => reject(new Error("The file is not a supported image."));
        image.src = url;
    });

/**
 * Gets the areas of an image to search: the entire image and then squares, which get smaller in each round.
 * The squares overlap by half, so a QR code at most half of the size of a square is entirely inside one of them.
 * @param width The width of the image.
 * @param height The height of the image.
 * @returns The areas in the order to search them.
 */
function* getAreas(width: number, height: number): Generator<Area> {
    yield { x: 0, y: 0, width, height };

    for (let size = Math.min(width, height); size >= minPartSize; size /= partSizeStep) {
        for (const y of getOffsets(height, size)) {
            for (const x of getOffsets(width, size)) {
                yield { x, y, width: size, height: size };
            }
        }
    }
}

/**
 * Gets the evenly spaced offsets of parts, which cover a length and overlap at least by half.
 * @param length The length to cover.
 * @param size The size of a part.
 * @returns The offsets of the parts.
 */
const getOffsets = (length: number, size: number): number[] => {
    const steps = Math.ceil((length - size) / (size / 2));
    return Array.from({ length: steps + 1 }, (_, i) => (steps === 0 ? 0 : (i * (length - size)) / steps));
};

/**
 * Draws an area of an image to a canvas with a size suitable for the decoder.
 * @param canvas The canvas, the previous content of which is replaced.
 * @param image The image.
 * @param area The area of the image to draw.
 */
const drawArea = (canvas: HTMLCanvasElement, image: HTMLImageElement, area: Area) => {
    const isEntireImage = area.width === image.naturalWidth && area.height === image.naturalHeight;
    const longestSide = Math.max(area.width, area.height);
    const scale = isEntireImage
        ? Math.min(1, maxDecodeSize / longestSide)
        : Math.min(maxEnlargement, partDecodeSize / longestSide);
    const width = Math.max(1, Math.round(area.width * scale));
    const height = Math.max(1, Math.round(area.height * scale));

    canvas.width = width + 2 * margin;
    canvas.height = height + 2 * margin;
    const context = canvas.getContext("2d", { willReadFrequently: true });
    if (!context) {
        throw new Error("Unable to get 2d context from canvas");
    }
    context.fillStyle = "white";
    context.fillRect(0, 0, canvas.width, canvas.height);
    context.imageSmoothingQuality = "high";
    context.drawImage(image, area.x, area.y, area.width, area.height, margin, margin, width, height);
};

export { readQrCode };
