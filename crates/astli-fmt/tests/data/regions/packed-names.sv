(* astli_fmt_regions *)
module shim (
  // > Write
    // > Request
input logic wr_req_i,
input logic [Cfg.AxiAddressWidth-1:0] wr_addr_i,
input logic [Words-1:0][Cfg.AxiDataWidth-1:0] wr_data_i,
input logic [Words-1:0][(Cfg.AxiDataWidth/8)-1:0] wr_be_i,
    // > Response
output logic wr_valid_o,
output logic [Cfg.AxiIdWidth-1:0] wr_id_o,
  // > Read
    // > Request
input logic rd_req_i,
input logic [Cfg.AxiAddressWidth-1:0] rd_addr_i
);
  // Pipeline
    logic valid;
    logic [Words-1:0][Cfg.AxiDataWidth-1:0] data [2];
endmodule
