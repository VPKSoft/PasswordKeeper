// @ts-check
// Note: type annotations allow type checking and IDEs autocompletion

const { themes } = require("prism-react-renderer");

/** @type {import('@docusaurus/types').Config} */
const config = {
    title: "PasswordKeeper help",
    tagline: "Secure your login data",
    favicon: "img/favicon.ico",

    // Set the production url of your site here
    url: "https://vpksoft.github.io",
    // Set the /<baseUrl>/ pathname under which your site is served
    // For GitHub pages deployment, it is often '/<projectName>/'
    baseUrl: "/PasswordKeeper/",

    // GitHub pages deployment config.
    // If you aren't using GitHub pages, you don't need these.
    organizationName: "VPKSoft", // Usually your GitHub org/user name.
    projectName: "PasswordKeeper", // Usually your repo name.
    trailingSlash: false,

    onBrokenLinks: "throw",
    markdown: {
        hooks: {
            onBrokenMarkdownLinks: "warn",
        },
    },

    // Even if you don't use internalization, you can use this field to set useful
    // metadata like html lang. For example, if your site is Chinese, you may want
    // to replace "en" with "zh-Hans".
    i18n: {
        defaultLocale: "en",
        locales: ["en", "fi"],
    },
    presets: [
        [
            "classic",
            /** @type {import('@docusaurus/preset-classic').Options} */
            ({
                docs: {
                    sidebarPath: require.resolve("./sidebars.js"),
                },
                theme: {
                    customCss: require.resolve("./src/css/custom.css"),
                },
            }),
        ],
    ],

    themeConfig:
        /** @type {import('@docusaurus/preset-classic').ThemeConfig} */
        ({
            image: "img/vpksoft-social-card.png",
            // Remove when the server version is released
            announcementBar: {
                id: "server-version-not-released",
                content:
                    'This help describes the coming version, which keeps the passwords on a server. It is not released yet. For version 0.9.2, see <a target="_blank" rel="noopener noreferrer" href="https://github.com/VPKSoft/PasswordKeeper/tree/app-v0.9.2/PasswordKeeper-help/docs">its help on GitHub</a>.',
                isCloseable: false,
            },
            navbar: {
                title: "PasswordKeeper help",
                logo: {
                    alt: "VPKSoft logo",
                    src: "img/logo.svg",
                },
                items: [
                    {
                        type: "docSidebar",
                        sidebarId: "tutorialSidebar",
                        position: "left",
                        label: "Tutorial",
                    },
                    {
                        href: "https://github.com/VPKSoft/PasswordKeeper",
                        label: "GitHub",
                        position: "right",
                    },
                    {
                        type: "localeDropdown",
                        position: "left",
                    },
                ],
            },
            footer: {
                style: "dark",
                links: [
                    {
                        title: "Docs",
                        items: [
                            {
                                label: "Help",
                                to: "/docs/intro",
                            },
                        ],
                    },
                    {
                        title: "More",
                        items: [
                            {
                                label: "GitHub",
                                href: "https://github.com/VPKSoft/PasswordKeeper",
                            },
                        ],
                    },
                ],
                copyright: `Copyright © ${new Date().getFullYear()} VPKSoft`,
            },
            prism: {
                theme: themes.github,
                darkTheme: themes.dracula,
            },
        }),
};

module.exports = config;
