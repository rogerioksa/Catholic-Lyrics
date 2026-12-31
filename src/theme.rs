//! Temas visuais das apresentações.

use egui::Color32;
use serde::{Deserialize, Serialize};

/// Identificador de um tema visual de apresentação.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeId {
    /// Estilo PowerPoint/missal: fundo branco, título vermelho centralizado,
    /// texto preto em serifa itálica (igual aos slides-imagem importados do PPT).
    #[default]
    Missal,
    /// Azul profundo com destaque dourado.
    Noite,
    /// Fundo claro e quente, ideal para salas bem iluminadas.
    Marfim,
    /// Roxo intenso com destaque lilás.
    Aurora,
    /// Verde escuro com destaque amarelo.
    Folha,
    /// Vermelho profundo com destaque rosado.
    Carmesim,
}

/// Paleta de cores completa usada para desenhar um slide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemePalette {
    pub name: &'static str,
    pub bg: Color32,
    pub title: Color32,
    pub body: Color32,
    pub accent: Color32,
    pub muted: Color32,
    /// Estilo visual de slide do PowerPoint/missal, adotado por todos os temas:
    /// título Times centralizado, corpo Arial justificado, sem barra lateral.
    pub ppt_style: bool,
}

impl ThemeId {
    /// Todos os temas disponíveis, na ordem exibida na interface.
    pub const ALL: [ThemeId; 6] = [
        ThemeId::Missal,
        ThemeId::Noite,
        ThemeId::Marfim,
        ThemeId::Aurora,
        ThemeId::Folha,
        ThemeId::Carmesim,
    ];

    /// Nome amigável (em português) do tema.
    pub fn label(self) -> &'static str {
        match self {
            ThemeId::Missal => "Missal",
            ThemeId::Noite => "Noite",
            ThemeId::Marfim => "Marfim",
            ThemeId::Aurora => "Aurora",
            ThemeId::Folha => "Folha",
            ThemeId::Carmesim => "Carmesim",
        }
    }

    /// Paleta de cores correspondente.
    pub fn palette(self) -> ThemePalette {
        match self {
            ThemeId::Missal => ThemePalette {
                name: "Missal",
                bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                title: Color32::from_rgb(0xC0, 0x00, 0x00),
                body: Color32::from_rgb(0x00, 0x00, 0x00),
                accent: Color32::from_rgb(0xC0, 0x00, 0x00),
                muted: Color32::from_rgb(0x40, 0x40, 0x40),
                ppt_style: true,
            },
            ThemeId::Noite => ThemePalette {
                name: "Noite",
                bg: Color32::from_rgb(0x0F, 0x17, 0x2A),
                title: Color32::from_rgb(0xF8, 0xFA, 0xFC),
                body: Color32::from_rgb(0xCB, 0xD5, 0xE1),
                accent: Color32::from_rgb(0xF5, 0x9E, 0x0B),
                muted: Color32::from_rgb(0x94, 0xA3, 0xB8),
                ppt_style: true,
            },
            ThemeId::Marfim => ThemePalette {
                name: "Marfim",
                bg: Color32::from_rgb(0xF8, 0xF5, 0xEF),
                title: Color32::from_rgb(0x1F, 0x29, 0x37),
                body: Color32::from_rgb(0x37, 0x41, 0x51),
                accent: Color32::from_rgb(0xB4, 0x53, 0x09),
                muted: Color32::from_rgb(0x6B, 0x62, 0x57),
                ppt_style: true,
            },
            ThemeId::Aurora => ThemePalette {
                name: "Aurora",
                bg: Color32::from_rgb(0x2E, 0x10, 0x65),
                title: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                body: Color32::from_rgb(0xE9, 0xD5, 0xFF),
                accent: Color32::from_rgb(0xF0, 0xAB, 0xFC),
                muted: Color32::from_rgb(0xA7, 0x8B, 0xFA),
                ppt_style: true,
            },
            ThemeId::Folha => ThemePalette {
                name: "Folha",
                bg: Color32::from_rgb(0x05, 0x2E, 0x16),
                title: Color32::from_rgb(0xF0, 0xFD, 0xF4),
                body: Color32::from_rgb(0xD1, 0xFA, 0xE5),
                accent: Color32::from_rgb(0xFD, 0xE0, 0x47),
                muted: Color32::from_rgb(0x6E, 0xE7, 0xB7),
                ppt_style: true,
            },
            ThemeId::Carmesim => ThemePalette {
                name: "Carmesim",
                bg: Color32::from_rgb(0x45, 0x0A, 0x0A),
                title: Color32::from_rgb(0xFE, 0xF2, 0xF2),
                body: Color32::from_rgb(0xFE, 0xCA, 0xCA),
                accent: Color32::from_rgb(0xFC, 0xA5, 0xA5),
                muted: Color32::from_rgb(0xF8, 0x71, 0x71),
                ppt_style: true,
            },
        }
    }
}

/// Converte uma cor do egui para o formato hexadecimal `#rrggbb` usado no HTML.
pub fn hex(color: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_themes_have_distinct_names_and_backgrounds() {
        let mut names = std::collections::HashSet::new();
        let mut bgs = std::collections::HashSet::new();
        for theme in ThemeId::ALL {
            let palette = theme.palette();
            assert!(
                names.insert(palette.name),
                "nome repetido: {}",
                palette.name
            );
            assert!(bgs.insert(palette.bg), "fundo repetido em {theme:?}");
            assert_eq!(palette.name, theme.label());
        }
    }

    #[test]
    fn hex_formats_rgb() {
        assert_eq!(hex(Color32::from_rgb(15, 23, 42)), "#0f172a");
        assert_eq!(hex(Color32::from_rgb(0, 0, 0)), "#000000");
        assert_eq!(hex(Color32::from_rgb(255, 255, 255)), "#ffffff");
    }

    #[test]
    fn theme_default_is_missal() {
        assert_eq!(ThemeId::default(), ThemeId::Missal);
        // Todos os temas adotam o perfil visual do Missal.
        for theme in ThemeId::ALL {
            assert!(
                theme.palette().ppt_style,
                "tema {theme:?} sem perfil Missal"
            );
        }
    }
}
