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

import classNames from "classnames";
import * as React from "react";
import { styled } from "styled-components";
import { darkModeMenuBackground, lightModeMenuBackground } from "./AntdConstants";
import { type ActionNames, type AppMenuProps, StyledAppMenu, type VaultActionNames } from "./AppMenu";
import { type AppToolbarProps, StyledAppToolbar } from "./AppToolbar";

/**
 * The props for the {@link AppMenuToolbar} component.
 */
type AppMenuToolbarProps = Omit<AppMenuProps, "onItemClick"> &
    AppToolbarProps & {
        /** A value indicating whether the application is in dark mode. */
        darkMode: boolean;
        /** Occurs when the  item was clicked. */
        exitClick: () => void;
        /** Occurs when the new file item was clicked. */
        newFileClick: () => void;
        /** Occurs when the preferences item was clicked. */
        settingsClick: () => void;
        /** Occurs when the server account item was clicked. */
        serverClick: () => void;
        /** Occurs when the about item was clicked. */
        aboutShowClick: () => void;
        /** Occurs when the close file item was clicked. */
        fileCloseClick: () => void;
        /** Occurs when the help item was clicked. */
        onHelpClick: () => void;
        /** Occurs when an item for the vault on the server was clicked. */
        onVaultAction: (action: VaultActionNames) => void;
    };

/**
 * A component for the application toolbar and menu for the PasswordKeeper.
 * @param param0 The component props: {@link AppMenuToolbarProps}.
 * @returns A component.
 */
const AppMenuToolbar = ({
    className, //
    entry,
    isNewFile,
    isfileChanged,
    isVault,
    readOnly,
    searchValue,
    darkMode,
    searchValueChanged,
    loadFileClick,
    saveFileClick,
    saveFileAsClick,
    editClick,
    addClick,
    exitClick,
    deleteClick,
    newFileClick,
    settingsClick,
    serverClick,
    aboutShowClick,
    lockViewClick,
    fileCloseClick,
    onHelpClick,
    filePreferencesClick,
    onVaultAction,
    testClick,
}: AppMenuToolbarProps) => {
    const onItemClick = React.useCallback(
        (action: ActionNames) => {
            switch (action) {
                case "open": {
                    loadFileClick();
                    break;
                }
                case "save": {
                    saveFileClick();
                    break;
                }
                case "saveas": {
                    saveFileAsClick();
                    break;
                }
                case "exit": {
                    exitClick();
                    break;
                }
                case "additem": {
                    addClick();
                    break;
                }
                case "edit": {
                    editClick();
                    break;
                }
                case "delete": {
                    deleteClick();
                    break;
                }
                case "new": {
                    newFileClick();
                    break;
                }
                case "settings": {
                    settingsClick();
                    break;
                }
                case "server": {
                    serverClick();
                    break;
                }
                case "about": {
                    aboutShowClick();
                    break;
                }
                case "close": {
                    fileCloseClick();
                    break;
                }

                case "help": {
                    onHelpClick();
                    break;
                }

                case "file_preferences": {
                    filePreferencesClick();
                    break;
                }

                default: {
                    onVaultAction(action);
                    break;
                }
            }
        },
        [
            aboutShowClick,
            addClick,
            deleteClick,
            editClick,
            exitClick,
            fileCloseClick,
            filePreferencesClick,
            loadFileClick,
            newFileClick,
            onHelpClick,
            onVaultAction,
            saveFileAsClick,
            saveFileClick,
            serverClick,
            settingsClick,
        ]
    );

    return (
        <div className={classNames(AppMenuToolbar.name, className)}>
            <StyledAppMenu //
                onItemClick={onItemClick}
                entry={entry}
                isNewFile={isNewFile}
                isfileChanged={isfileChanged}
                isVault={isVault}
                readOnly={readOnly}
                darkMode={darkMode}
            />
            <StyledAppToolbar //
                entry={entry}
                saveFileClick={saveFileClick}
                saveFileAsClick={saveFileAsClick}
                loadFileClick={loadFileClick}
                editClick={editClick}
                addClick={addClick}
                deleteClick={deleteClick}
                lockViewClick={lockViewClick}
                searchValue={searchValue}
                searchValueChanged={searchValueChanged}
                filePreferencesClick={filePreferencesClick}
                testClick={testClick}
                isVault={isVault}
                readOnly={readOnly}
                onVaultAction={onVaultAction}
                darkMode={darkMode}
            />
        </div>
    );
};

const StyledAppMenuToolbar = styled(AppMenuToolbar)`
    display: flex;
    flex-direction: column;
    min-height: 0px;
    margin-bottom: 6px;
    flex: none;
    background-color: ${props => (props.darkMode ? darkModeMenuBackground : lightModeMenuBackground)};
`;

export { StyledAppMenuToolbar };
