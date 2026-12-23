/*
MIT License

Copyright (c) 2024 Petteri Kautonen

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

import type { IconDefinition } from "@fortawesome/fontawesome-svg-core";
import {
    //
    faCircleInfo,
    faCircleQuestion,
    faClockRotateLeft,
    faDoorOpen,
    faFileExport,
    faFileImport,
    faFolderPlus,
    faGear,
    faGlobe,
    faPen,
    faRotate,
    faServer,
    faSliders,
    faSquarePlus,
    faTrashArrowUp,
    faTrashCan,
    faUserGroup,
    faUserPlus,
} from "@fortawesome/free-solid-svg-icons";
import { FontAwesomeIcon } from "@fortawesome/react-fontawesome";
import { Menu, type MenuProps } from "antd";
import classNames from "classnames";
import type { MenuInfo, MenuMode } from "rc-menu/lib/interface";
import * as React from "react";
import { styled } from "styled-components";
import { useLocalize } from "../../I18n";
import { canModify } from "../../misc/DataUtils";
import type { DataEntry } from "../../types/PasswordEntry";
import type { CommonProps } from "../Types";
import { darkModeMenuBackground, lightModeMenuBackground } from "./AntdConstants";

/** The actions that are available only when the vault is displayed. */
type VaultActionNames =
    | "sync"
    | "import"
    | "export"
    | "add_directory"
    | "history"
    | "deleted_entries"
    | "sharing"
    | "groups";

type ActionNames =
    | "exit"
    | "additem"
    | "edit"
    | "delete"
    | "settings"
    | "about"
    | "help"
    | "file_preferences"
    | "server"
    | "browsers"
    | VaultActionNames;

const makeKey = (action: ActionNames) => {
    return `"menu":${action}`;
};

/**
 * Creates the application menu structure with localization for the menu item names.
 * @param localize The localization function.
 * @param entry The currently selected item.
 * @param localizeVault The localization function for the vault.
 * @param localizeSharing The localization function for sharing.
 * @param isOpen A value indicating whether the vault is displayed.
 * @param readOnly A value indicating whether nothing can be changed.
 * @param hasBrowsers A value indicating whether the browser extension can be used.
 * @returns A localized menu structure for the application.
 */
const appMenuData = (
    localize: (entryName: string, defaultValue?: string | undefined) => string,
    entry: DataEntry | undefined,
    localizeVault: (entryName: string) => string,
    localizeSharing: (entryName: string) => string,
    isOpen: boolean,
    readOnly: boolean,
    hasBrowsers: boolean
): MenuProps["items"] => {
    const vaultItem = (action: VaultActionNames, text: string, icon: IconDefinition, disabled: boolean) => ({
        label: localizeVault(text),
        key: makeKey(action),
        icon: <FontAwesomeIcon icon={icon} />,
        disabled,
    });
    const result: MenuProps["items"] = [
        {
            label: localize("menuFile"),
            key: "menu:menuFile",
            children: [
                vaultItem("sync", "sync", faRotate, readOnly),
                vaultItem("import", "importFile", faFileImport, readOnly),
                vaultItem("export", "exportFile", faFileExport, !isOpen),
                {
                    label: localizeVault("notePreferences"),
                    key: makeKey("file_preferences"),
                    icon: <FontAwesomeIcon icon={faSliders} />,
                    disabled: readOnly,
                },
                {
                    label: localize("appExit"),
                    key: makeKey("exit"),
                    icon: <FontAwesomeIcon icon={faDoorOpen} />,
                },
            ],
        },
        {
            label: localize("menuItems"),
            key: "menu:menuEdit",
            children: [
                {
                    label: localize("itemAdd"),
                    key: makeKey("additem"),
                    icon: <FontAwesomeIcon icon={faSquarePlus} />,
                    disabled: readOnly,
                },
                vaultItem("add_directory", "addDirectory", faFolderPlus, readOnly),
                {
                    label: localize("itemEdit"),
                    key: makeKey("edit"),
                    icon: <FontAwesomeIcon icon={faPen} />,
                    disabled: entry === undefined || readOnly || entry.vault?.isDamaged || !canModify(entry),
                },
                {
                    label: localize("itemDelete"),
                    key: makeKey("delete"),
                    icon: <FontAwesomeIcon icon={faTrashCan} />,
                    disabled: entry === undefined || readOnly || !canModify(entry),
                },
                vaultItem(
                    "history",
                    "history",
                    faClockRotateLeft,
                    readOnly || entry === undefined || entry.parentId === -1
                ),
                {
                    label: localizeSharing("sharing"),
                    key: makeKey("sharing"),
                    icon: <FontAwesomeIcon icon={faUserPlus} />,
                    disabled: !entry?.vault?.isShared,
                },
                vaultItem("deleted_entries", "deletedEntries", faTrashArrowUp, readOnly),
            ],
        },
        {
            key: "menu:menuTools",
            label: localize("menuTools"),
            children: [
                {
                    label: localize("menuSettings"),
                    key: makeKey("settings"),
                    icon: <FontAwesomeIcon icon={faGear} />,
                },
                {
                    label: localize("serverAccount"),
                    key: makeKey("server"),
                    icon: <FontAwesomeIcon icon={faServer} />,
                },
                {
                    label: localizeSharing("groups"),
                    key: makeKey("groups"),
                    icon: <FontAwesomeIcon icon={faUserGroup} />,
                    disabled: !isOpen,
                },
                ...(hasBrowsers
                    ? [
                          {
                              label: localize("browsers"),
                              key: makeKey("browsers"),
                              icon: <FontAwesomeIcon icon={faGlobe} />,
                          },
                      ]
                    : []),
                {
                    label: localize("help"),
                    key: makeKey("help"),
                    icon: <FontAwesomeIcon icon={faCircleQuestion} />,
                },
                {
                    label: localize("about"),
                    key: makeKey("about"),
                    icon: <FontAwesomeIcon icon={faCircleInfo} />,
                },
            ],
        },
    ];

    return result;
};

/**
 * The props for the {@link AppMenu} component.
 */
export type AppMenuProps = {
    /** The currently selected {@link DataEntry} item. */
    entry: DataEntry | undefined;
    /** A value indicating whether the vault is displayed. */
    isOpen: boolean;
    /** A value indicating whether nothing can be changed. */
    readOnly: boolean;
    /** A value indicating whether the browser extension can be used. */
    hasBrowsers: boolean;
    /** The mode of the application menu. */
    mode?: MenuMode;
    /** A value indicating whether to use dark mode with the application. */
    darkMode: boolean;
    /** Occurs when a menu item was clicked. */
    onItemClick: (action: ActionNames) => void;
} & CommonProps;

/**
 * A component for the application menu for the PasswordKeeper.
 * @param param0 The component props {@link AppMenuProps}.
 * @returns A component.
 */
const AppMenu = ({
    className, //
    entry,
    isOpen,
    readOnly,
    hasBrowsers,
    mode = "horizontal",
    onItemClick,
}: AppMenuProps) => {
    const lm = useLocalize("menu");
    const lv = useLocalize("vault");
    const lh = useLocalize("sharing");

    // Memoize the menu to prevent re-rendering all the time.
    const menuData = React.useMemo(() => {
        return appMenuData(lm, entry, lv, lh, isOpen, readOnly, hasBrowsers);
    }, [entry, hasBrowsers, isOpen, lh, lm, lv, readOnly]);

    const onClick: MenuProps["onClick"] = React.useCallback(
        (e: MenuInfo) => {
            const key = e.key.split(":")[1] as ActionNames;
            onItemClick(key);
        },
        [onItemClick]
    );

    return (
        <div className={classNames(AppMenu.name, className)}>
            <Menu //
                mode={mode}
                items={menuData}
                onClick={onClick}
            />
        </div>
    );
};

const StyledAppMenu = styled(AppMenu)`
    display: flex;
    flex-direction: column;
    min-height: 0px;
    padding-bottom: 10px;
    background-color: ${props => (props.darkMode ? darkModeMenuBackground : lightModeMenuBackground)};
`;

export { StyledAppMenu };

export type { ActionNames, VaultActionNames };
