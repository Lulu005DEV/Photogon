//! What the file dialogs are wanted for.

use photogon_core::io::ExportFormat;

#[derive(Clone, Debug, PartialEq)]
pub enum FileRequest {
    Open,
    /// `choose` asks for a new name; `close` closes the tab once saved.
    Save {
        tab: u64,
        choose: bool,
        close: bool,
    },
    Export {
        tab: u64,
        format: ExportFormat,
        options: photogon_core::io::Options,
        /// Several sizes: the picked name is the stem of every file. Empty
        /// for one file written under the picked name, at `options.resize`.
        sizes: Vec<photogon_core::io::sizes::Size>,
    },
    /// Write one file in the Quick Export format (see Preferences).
    QuickExport {
        tab: u64,
    },
    /// The chosen layers as PNG files, trimmed: one under a picked name, more
    /// in a picked folder.
    QuickExportLayers {
        tab: u64,
    },
    /// Save to another file without moving the tab to it.
    SaveCopy {
        tab: u64,
    },
    /// Add a file to the current document as a smart object, which stays
    /// linked to the file or not.
    Place {
        linked: bool,
    },
    /// Put another file into the active smart object.
    ReplaceContents,
    /// Write what is in the active smart object to a file of its own.
    ExportContents,
    /// Read the files of linked smart objects again.
    UpdateLinked,
    /// Open a picture as a new document whose layer is a smart object.
    OpenSmart,
    /// Open a file as a kind of file the person names.
    OpenAs,
    /// One file for each slice.
    ExportSlices {
        tab: u64,
    },
    /// A trained model the person downloaded by hand.
    ModelFile,
    /// Photoshop brush files.
    ImportBrushes,
    /// Photoshop files with gradients, patterns, styles, shapes or swatches.
    ImportPresets,
    /// Layer style contours from a file, and yours to one.
    LoadContours,
    SaveContours,
    /// The adjustment layers as a color table.
    SaveLookup,
    /// Writes the brushes with these names to a brush file.
    ExportBrushes(Vec<String>),
}
