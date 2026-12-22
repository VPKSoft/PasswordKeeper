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

import classNames from "classnames";
import * as React from "react";
import { styled } from "styled-components";
import type { CommonProps } from "../Types";
import { darkModeMenuBackground, lightModeMenuBackground } from "../app/AntdConstants";

/**
 * The props for the {@link CountdownRing} component.
 */
type CountdownRingProps = {
    /** The whole seconds left. */
    remaining: number;
    /** The seconds of a full ring. */
    duration: number;
    darkMode: boolean;
} & CommonProps;

const size = 60;
const strokeWidth = 10;

/**
 * A ring that empties as the time runs out, with the seconds left in the middle.
 * The component has no clock of its own: it only displays the time it is given.
 * @param param0 The component props: {@link CountdownRingProps}.
 * @returns A component.
 */
const CountdownRing = ({
    className, //
    remaining,
    duration,
}: CountdownRingProps) => {
    const circle = { cx: size / 2, cy: size / 2, r: (size - strokeWidth) / 2, fill: "none", strokeWidth };
    // The ring moves during the second that is displayed, so it's empty when the last second ends.
    const left = Math.max(remaining - 1, 0) / duration;

    return (
        <div className={classNames(CountdownRingStyled.name, className)}>
            <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`} aria-hidden="true">
                <circle className="Trail" {...circle} />
                <circle className="Left" {...circle} pathLength={1} strokeDasharray={1} strokeDashoffset={left - 1} />
            </svg>
            <div className="CountDown">{remaining}</div>
        </div>
    );
};

const CountdownRingStyled = styled(CountdownRing)`
    position: relative;
    width: ${size}px;
    height: ${size}px;
    flex-shrink: 0;
    svg {
        display: block;
        transform: rotate(-90deg);
    }
    .Trail {
        stroke: ${props => (props.darkMode ? "#ffffff" : "#e4adff")};
    }
    .Left {
        stroke: ${props => (props.darkMode ? "#0bbc91" : "#aa00ff")};
        transition: stroke-dashoffset 1s linear;
    }
    .CountDown {
        position: absolute;
        inset: 0;
        display: flex;
        align-items: center;
        justify-content: center;
        color: ${props => (props.darkMode ? lightModeMenuBackground : darkModeMenuBackground)};
        font-weight: bolder;
    }
`;

export { CountdownRingStyled };
