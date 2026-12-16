//! Names-only gene tables of old builds, from ck3-save-updater's game_data/genes, copyright (c) 2026
//! Dustin Darcy. They hold gene names, template names and index numbers, and no mod content.
pub struct Table {
    pub folder: &'static str,
    pub name: &'static str,
    /// The game versions whose own genes it holds.
    pub game_lines: &'static [&'static str],
    /// The launcher entries it stands in for.
    pub stands_in: &'static [&'static str],
    pub files: &'static [(&'static str, &'static str)],
}
/// The genes a late-2022 build of Ethnicities and Portraits Expanded appended to every face.
pub const TAIL: &str = "epe_2022-12_tail";
pub static TABLES: &[Table] = &[
    Table {
        folder: "cfp_3.1.11",
        name: "Community Flavor Pack 3.1.11",
        game_lines: &[],
        stands_in: &[
            "mod/cfp_3.1.5.mod",
            "mod/cfp_3.1.11.mod",
            "mod/ugc_2220098919.mod",
        ],
        files: &[
            (
                "02_genes_accessories_misc.txt",
                include_str!("data/genes/cfp_3.1.11/02_genes_accessories_misc.txt"),
            ),
            (
                "03_genes_special_accessories_hairstyles.txt",
                include_str!("data/genes/cfp_3.1.11/03_genes_special_accessories_hairstyles.txt"),
            ),
            (
                "04_genes_special_accessories_beards.txt",
                include_str!("data/genes/cfp_3.1.11/04_genes_special_accessories_beards.txt"),
            ),
            (
                "05_genes_special_accessories_clothes.txt",
                include_str!("data/genes/cfp_3.1.11/05_genes_special_accessories_clothes.txt"),
            ),
            (
                "06_genes_special_accessories_headgear.txt",
                include_str!("data/genes/cfp_3.1.11/06_genes_special_accessories_headgear.txt"),
            ),
            (
                "07_genes_special_accessories_misc.txt",
                include_str!("data/genes/cfp_3.1.11/07_genes_special_accessories_misc.txt"),
            ),
            (
                "08_genes_special_visual_traits.txt",
                include_str!("data/genes/cfp_3.1.11/08_genes_special_visual_traits.txt"),
            ),
            (
                "CFP_genes_special_accessories_earrings.txt",
                include_str!("data/genes/cfp_3.1.11/CFP_genes_special_accessories_earrings.txt"),
            ),
            (
                "CFP_genes_special_accessories_hands.txt",
                include_str!("data/genes/cfp_3.1.11/CFP_genes_special_accessories_hands.txt"),
            ),
            (
                "CFP_genes_special_accessories_necklaces.txt",
                include_str!("data/genes/cfp_3.1.11/CFP_genes_special_accessories_necklaces.txt"),
            ),
        ],
    },
    Table {
        folder: "epe_1.6.0",
        name: "Ethnicities and Portraits Expanded 1.6.0",
        game_lines: &[],
        stands_in: &["mod/ugc_2507209632.mod"],
        files: &[
            (
                "00_genes_color.txt",
                include_str!("data/genes/epe_1.6.0/00_genes_color.txt"),
            ),
            (
                "01_genes_morph.txt",
                include_str!("data/genes/epe_1.6.0/01_genes_morph.txt"),
            ),
            (
                "03_genes_special_accessories_hairstyles.txt",
                include_str!("data/genes/epe_1.6.0/03_genes_special_accessories_hairstyles.txt"),
            ),
            (
                "04_genes_special_accessories_beards.txt",
                include_str!("data/genes/epe_1.6.0/04_genes_special_accessories_beards.txt"),
            ),
            (
                "05_genes_special_accessories_clothes.txt",
                include_str!("data/genes/epe_1.6.0/05_genes_special_accessories_clothes.txt"),
            ),
            (
                "05_genes_special_accessories_clothes_2.txt",
                include_str!("data/genes/epe_1.6.0/05_genes_special_accessories_clothes_2.txt"),
            ),
            (
                "06_genes_special_accessories_headgear.txt",
                include_str!("data/genes/epe_1.6.0/06_genes_special_accessories_headgear.txt"),
            ),
            (
                "06_genes_special_accessories_headgear_2.txt",
                include_str!("data/genes/epe_1.6.0/06_genes_special_accessories_headgear_2.txt"),
            ),
            (
                "06_genes_special_accessories_special_headgear.txt",
                include_str!(
                    "data/genes/epe_1.6.0/06_genes_special_accessories_special_headgear.txt"
                ),
            ),
            (
                "07_genes_special_accessories_misc.txt",
                include_str!("data/genes/epe_1.6.0/07_genes_special_accessories_misc.txt"),
            ),
            (
                "08_genes_special_visual_traits.txt",
                include_str!("data/genes/epe_1.6.0/08_genes_special_visual_traits.txt"),
            ),
            (
                "09_genes_special_accessories_cosmetics_extra.txt",
                include_str!(
                    "data/genes/epe_1.6.0/09_genes_special_accessories_cosmetics_extra.txt"
                ),
            ),
            (
                "10_genes_special_accessories_sub_surface_scattering.txt",
                include_str!(
                    "data/genes/epe_1.6.0/10_genes_special_accessories_sub_surface_scattering.txt"
                ),
            ),
            (
                "EPE_genes_special_accessories_earrings.txt",
                include_str!("data/genes/epe_1.6.0/EPE_genes_special_accessories_earrings.txt"),
            ),
            (
                "epe_genes_morph.txt",
                include_str!("data/genes/epe_1.6.0/epe_genes_morph.txt"),
            ),
        ],
    },
    Table {
        folder: "epe_2022-12_tail",
        name: "Ethnicities and Portraits Expanded, late 2022",
        game_lines: &[],
        stands_in: &[],
        files: &[(
            "zz_epe_2022_12_tail.txt",
            include_str!("data/genes/epe_2022-12_tail/zz_epe_2022_12_tail.txt"),
        )],
    },
    Table {
        folder: "vanilla_1.8.2",
        name: "Crusader Kings III 1.8.2",
        game_lines: &["1.7", "1.8"],
        stands_in: &[],
        files: &[
            (
                "00_genes_color.txt",
                include_str!("data/genes/vanilla_1.8.2/00_genes_color.txt"),
            ),
            (
                "01_genes_morph.txt",
                include_str!("data/genes/vanilla_1.8.2/01_genes_morph.txt"),
            ),
            (
                "02_genes_accessories_misc.txt",
                include_str!("data/genes/vanilla_1.8.2/02_genes_accessories_misc.txt"),
            ),
            (
                "03_genes_special_accessories_hairstyles.txt",
                include_str!(
                    "data/genes/vanilla_1.8.2/03_genes_special_accessories_hairstyles.txt"
                ),
            ),
            (
                "04_genes_special_accessories_beards.txt",
                include_str!("data/genes/vanilla_1.8.2/04_genes_special_accessories_beards.txt"),
            ),
            (
                "05_genes_special_accessories_clothes.txt",
                include_str!("data/genes/vanilla_1.8.2/05_genes_special_accessories_clothes.txt"),
            ),
            (
                "06_genes_special_accessories_headgear.txt",
                include_str!("data/genes/vanilla_1.8.2/06_genes_special_accessories_headgear.txt"),
            ),
            (
                "07_genes_special_accessories_misc.txt",
                include_str!("data/genes/vanilla_1.8.2/07_genes_special_accessories_misc.txt"),
            ),
            (
                "08_genes_special_visual_traits.txt",
                include_str!("data/genes/vanilla_1.8.2/08_genes_special_visual_traits.txt"),
            ),
            (
                "09_genes_special_misc.txt",
                include_str!("data/genes/vanilla_1.8.2/09_genes_special_misc.txt"),
            ),
        ],
    },
];
