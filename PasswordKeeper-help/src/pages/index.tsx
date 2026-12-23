import React from "react";
import clsx from "clsx";
import Layout from "@theme/Layout";
import HomepageFeatures from "@site/src/components/HomepageFeatures";
import Translate, { translate } from "@docusaurus/Translate";

import styles from "./index.module.css";

const HomepageHeader = () => {
    return (
        <header className={clsx("hero hero--primary", styles.heroBanner)}>
            <div className="container">
                <h1 className="hero__title">
                    <Translate id="help.bannerTitle">PasswordKeeper help</Translate>
                </h1>
                <p className="hero__subtitle">
                    <Translate id="help.bannerSubtitle">Secure your login data</Translate>
                </p>
            </div>
        </header>
    );
};

const Home = () => {
    return (
        <Layout
            title={translate({ message: "PasswordKeeper help", id: "help.bannerTitle" })}
            description={translate({ message: "How to install and use PasswordKeeper, share passwords and run a server of your own.", id: "help.description" })}
        >
            <HomepageHeader />
            <main>
                <HomepageFeatures />
            </main>
        </Layout>
    );
};

export default Home;
