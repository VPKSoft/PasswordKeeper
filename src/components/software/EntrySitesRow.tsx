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

import { faPlus, faTrashCan } from "@fortawesome/free-solid-svg-icons";
import { FontAwesomeIcon } from "@fortawesome/react-fontawesome";
import { Button, Checkbox, Input, Tooltip } from "antd";
import * as React from "react";
import { useLocalize } from "../../I18n";
import { getSites, getSuggestedSite, isSiteAddress } from "../../misc/EntryTypes";
import type { DataEntry, Site } from "../../types/PasswordEntry";

/**
 * The props for the {@link EntrySitesRow} component.
 */
type EntrySitesRowProps = {
    /** The login. */
    entry: DataEntry | null | undefined;
    /** A value indicating whether the sites can't be changed. */
    readOnly: boolean;
    /** Occurs when a site has been added. */
    onAdded: (address: string) => void;
    /** Occurs when a site has been changed. There are no changes if the user removed the site. */
    onChanged: (index: number, changes?: Partial<Site>) => void;
};

/**
 * A table row for the sites where the browser extension can fill in a login.
 * @param param0 The component props: {@link EntrySitesRowProps}.
 * @returns A component.
 */
const EntrySitesRow = ({ entry, readOnly, onAdded, onChanged }: EntrySitesRowProps) => {
    const le = useLocalize("entries");
    const suggested = readOnly ? undefined : getSuggestedSite(entry);

    return (
        <tr className="EntrySites">
            <td>
                <Tooltip title={le("sitesHint")}>
                    <div>{le("sites")}</div>
                </Tooltip>
            </td>
            <td>
                {getSites(entry).map(({ index, address, includesSubdomains }) => {
                    const isInvalid = address !== "" && !isSiteAddress(address);
                    return readOnly ? (
                        <div key={index} className="EntrySites-site">
                            {address}
                            {includesSubdomains && ` (${le("siteSubdomains")})`}
                        </div>
                    ) : (
                        <div key={index} className="EntrySites-site">
                            <Tooltip title={isInvalid && le("siteInvalid")}>
                                <Input
                                    value={address}
                                    onChange={e => onChanged(index, { address: e.target.value })}
                                    status={isInvalid ? "error" : undefined}
                                    placeholder="example.com"
                                    aria-label={le("siteAddress")}
                                    aria-invalid={isInvalid}
                                    autoComplete="off"
                                />
                            </Tooltip>
                            <Checkbox
                                checked={includesSubdomains}
                                onChange={e => onChanged(index, { includesSubdomains: e.target.checked })}
                            >
                                {le("siteSubdomains")}
                            </Checkbox>
                            <Tooltip title={le("removeSite")}>
                                <Button
                                    icon={<FontAwesomeIcon icon={faTrashCan} />}
                                    onClick={() => onChanged(index)}
                                    aria-label={le("removeSite")}
                                />
                            </Tooltip>
                        </div>
                    );
                })}
                {!readOnly && (
                    <div className="EntrySites-buttons">
                        {suggested && (
                            <Button icon={<FontAwesomeIcon icon={faPlus} />} onClick={() => onAdded(suggested)}>
                                {le("addSuggestedSite", undefined, { site: suggested }, false)}
                            </Button>
                        )}
                        <Button icon={<FontAwesomeIcon icon={faPlus} />} onClick={() => onAdded("")}>
                            {le("addSite")}
                        </Button>
                    </div>
                )}
            </td>
        </tr>
    );
};

export { EntrySitesRow };
