pub mod gatepb {
    include!(concat!(env!("OUT_DIR"), "/gatepb.rs"));
}

pub mod corepb {
    include!(concat!(env!("OUT_DIR"), "/corepb.rs"));
}

pub mod gamepb {
    pub mod userpb {
        #![allow(dead_code)]
        include!(concat!(env!("OUT_DIR"), "/gamepb.userpb.rs"));
    }

    pub mod plantpb {
        #![allow(dead_code)]
        include!(concat!(env!("OUT_DIR"), "/gamepb.plantpb.rs"));
    }

    pub mod friendpb {
        #![allow(dead_code)]
        include!(concat!(env!("OUT_DIR"), "/gamepb.friendpb.rs"));
    }

    pub mod visitpb {
        include!(concat!(env!("OUT_DIR"), "/gamepb.visitpb.rs"));
    }

    pub mod shoppb {
        #![allow(dead_code)]
        include!(concat!(env!("OUT_DIR"), "/gamepb.shoppb.rs"));
    }

    pub mod mallpb {
        include!(concat!(env!("OUT_DIR"), "/gamepb.mallpb.rs"));
    }

    pub mod taskpb {
        #![allow(dead_code)]
        include!(concat!(env!("OUT_DIR"), "/gamepb.taskpb.rs"));
    }

    pub mod emailpb {
        #![allow(dead_code)]
        include!(concat!(env!("OUT_DIR"), "/gamepb.emailpb.rs"));
    }

    pub mod itempb {
        #![allow(dead_code)]
        include!(concat!(env!("OUT_DIR"), "/gamepb.itempb.rs"));
    }

    pub mod qqvippb {
        include!(concat!(env!("OUT_DIR"), "/gamepb.qqvippb.rs"));
    }

    pub mod sharepb {
        include!(concat!(env!("OUT_DIR"), "/gamepb.sharepb.rs"));
    }

    pub mod illustratedpb {
        #![allow(dead_code)]
        include!(concat!(env!("OUT_DIR"), "/gamepb.illustratedpb.rs"));
    }

    pub mod redpacketpb {
        include!(concat!(env!("OUT_DIR"), "/gamepb.redpacketpb.rs"));
    }
}

// Re-export gamepb submodules for convenience
pub use gamepb::emailpb;
pub use gamepb::friendpb;
// illustratedpb is re-exported but not yet used externally
#[allow(unused_imports)]
pub use gamepb::illustratedpb;
pub use gamepb::itempb;
pub use gamepb::mallpb;
pub use gamepb::plantpb;
pub use gamepb::qqvippb;
pub use gamepb::redpacketpb;
pub use gamepb::sharepb;
pub use gamepb::shoppb;
pub use gamepb::taskpb;
pub use gamepb::userpb;
pub use gamepb::visitpb;
