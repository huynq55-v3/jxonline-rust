-- map_helper.lua
-- By: Dan_Deng(2004-06-28)
-- 主维护表，各五行、等级练级迷宫
Include("\\script\\activitysys\\npcdailog.lua")

lv_str={	"<#>Không đến cấp 10 ","<#>Hơn 10 cấp ","<#>Hơn 20 cấp ","<#>Hơn 30 cấp ","<#>Hơn 40 cấp ","<#>Hơn 50 cấp ","<#>Hơn 60 cấp ","<#>Hơn 70 cấp ","<#>Hơn 80 cấp ","<#>Hơn 90 cấp "}
map0 = {	"<#>Các Tân thủ thôn ",
			"<#>Gần bên Bổn môn, các thành thị nổi danh ",
			"<#>Kiếm Các Trung Nguyên, Kiếm Các Tây Nam, Kiếm Các Tây Bắc, La Tiêu sơn, Vũ Lăng sơn, Tần Lăng ",
			"<#>Thục Cương sơn, Miêu Lĩnh, Yến tử động, và Dược Vương động tầng 1, Khoái Hoạt Lâm ",
			"<#>Kinh Hoàng động, Phục Ngưu sơn Tây, Điểm Thương động tầng 3, Thiếu Lâm mật thất ",
			"<#>Hưởng Thủy động, Thiên Tâm động, và Động Đình Hồ sơn động, Băng Huyệt Mê Cung ",
			"<#>Thanh Loa đảo, 108 La Hán Trận, và Hoành sơn phái, Tương Dương vệ môn mật đạo ",
			"<#>Đại Tù động, Thanh Loa đảo sơn động, và Linh Cốc động, Lão Hổ động, Lâm Du Quan ",
			"<#>Sa mạc Địa Biểu, Phi Thiên động, Phù Dung động, Lưỡng Thủy động, Băng Hà động, Thanh Khê động, Trường Bạch sơn Cước ",
			"<#>Sa mạc sơn động tầng 1, 2 và Tiến Cúc động, Khoả Lang động, Trường Bạch sơn Nam Lộc, Trường Bạch sơn Bắc Lộc "}
map1 = {	"<#>Các Tân thủ thôn ",
			"<#>Gần bên Bổn môn, các thành thị nổi danh ",
			"<#>Kiếm Các Trung Nguyên, Kiếm Các Tây Nam, Kiếm Các Tây Bắc, La Tiêu sơn, Vũ Lăng sơn, Tần Lăng ",
			"<#>Vũ Di sơn, Tần Lăng tầng 1, và Bạch Vân động, thổ phỉ động ",
			"<#>Thanh Thành sơn, Điểm Thương sơn, và Phong Nhãn động, Điểm Thương động tầng 1, Thần Tiên động ",
			"<#>Hưởng Thủy động, Nghiệt Long động, Bảo Ngọc Hoa động, và Thiên Tầm Tháp tầng 1,2 ",
			"<#>Dương Giác động, Trúc Tơ động tầng 1, và Hoành sơn phái, Thiên Tầm Tháp tầng 3 ",
			"<#>Long Nhãn động, Tần Lăng tầng 2, và Trúc Tơ động tầng 2, Trường Giang Đầu, Lâm Du Quan ",
			"<#>Sa mạc Địa Biểu, Vũ Lăng động, Dương Trung động, Cổ Dương động, Nhạn Thạch động, Dược Vương động tầng 3, Tần Lăng tầng 3, Trường Bạch sơn Cước ",
			"<#>Sa mạc sơn động tầng 1,2,3, và Dược Vương động tầng 4, Tiến Cúc động, Trường Bạch sơn Nam Lộc, Trường Bạch sơn Bắc Lộc "}
map2 = {	"<#>Các Tân thủ thôn ",
			"<#>Gần bên Bổn môn, các thành thị nổi danh ",
			"<#>Kiếm Các Trung Nguyên, Kiếm Các Tây Nam, Kiếm Các Tây Bắc, La Tiêu sơn, Vũ Lăng sơn, Tần Lăng ",
			"<#>Bạch Vân động, Thục Cương sơn, thổ phỉ động, và Phục Ngưu sơn Đông, Kim Quang động ",
			"<#>Phong Nhãn động, Điểm Thương động tầng 1, Thần Tiên động, và Phục Ngưu sơn Tây, Kinh Hoàng động ",
			"<#>Hưởng Thủy động, Thiên Tầm Tháp tầng 1,2, và Tín Tướng tự địa đạo, ác Bá địa đạo ",
			"<#>Thiên Tầm Tháp tầng 3, 108 La Hán Trận, và Cấm địa mê cung, Hoành sơn phái ",
			"<#>Trường Giang Nguyên Đầu, Sơn Bảo động, và Đào Hoa Nguyên, Dược Vương động tầng 2, Lâm Du Quan ",
			"<#>Sa mạc Địa Biểu, Phi Thiên động, Phù Dung động, Dương Trung động, Cổ Dương động, Dược Vương động tầng 3, Trường Bạch sơn Cước ",
			"<#>Sa mạc sơn động tầng 1, 2, 3, và Khoả Lang động, Tiến Cúc động, Trường Bạch sơn Nam Lộc, Trường Bạch sơn Bắc Lộc "}
map3 = {	"<#>Các Tân thủ thôn ",
			"<#>Gần bên Bổn môn, các thành thị nổi danh ",
			"<#>Kiếm Các Trung Nguyên, Kiếm Các Tây Nam, Kiếm Các Tây Bắc, La Tiêu sơn, Vũ Lăng sơn, Tần Lăng ",
			"<#>Phục Ngưu sơn Đông, Kim Quang động, và Tần Lăng tầng 1, Vũ Di sơn ",
			"<#>Tỏa Vân động, Long Cung động, và Điểm Thương động tầng 2, Thanh Thành sơn, Điểm Thương sơn ",
			"<#>Hưởng Thủy động, Biện Kinh Thiết Tháp tầng 1, 2, 3, và Tường Vân động tầng 1, Ngự Hoa Viên sơn động ",
			"<#>Tường Vân động tầng 2, 3, 4, và Thiên Nhẫn Thánh động, Dương Giác động, Trúc Tơ động tầng 1 ",
			"<#>Dược Vương động tầng 2, Lão Hổ động, Tường Vân động 5 tầng, Linh Cốc động, Lâm Du Quan ",
			"<#>Sa mạc Địa Biểu, Vũ Lăng động, Vô danh động, Nhạn Thạch động, Tần Lăng tầng 3, Trường Bạch sơn Cước ",
			"<#>Sa mạc sơn động tầng 1, 2, 3, và Dược Vương động tầng 4, Cán Viên động, Trường Bạch sơn Nam Lộc, Trường Bạch sơn Bắc Lộc "}
map4 = {	"<#>Các Tân thủ thôn ",
			"<#>Gần bên Bổn môn, các thành thị nổi danh ",
			"<#>Kiếm Các Trung Nguyên, Kiếm Các Tây Nam, Kiếm Các Tây Bắc, La Tiêu sơn, Vũ Lăng sơn, Tần Lăng ",
			"<#>Miêu Lĩnh, Dược Vương động tầng 1, Khoái Hoạt Lâm, và Phục Ngưu sơn Đông, Kim Quang động, Tuyết Báo động tầng 1, 2 ",
			"<#>Kiến Tính Phong sơn động, Kê Quán động, Hoàng Hà Nguyên Đầu, và Tỏa Vân động, Điểm Thương động tầng 2 ",
			"<#>Hưởng Thủy động, Băng Huyệt Mê Cung, Lưu Tiên động tầng 1, và Thiết Tháp tầng 1,2,3 ",
			"<#>Hoành sơn phái, Tương Dương Vệ môn mật đạo, và Lưu Tiên động tầng 2,3,4 ",
			"<#>Đào Hoa Nguyên, Lưu Tiên động tầng 5, 6 và Tần Lăng tầng 2, Long Nhãn động, Lâm Du Quan ",
			"<#>Sa mạc Địa Biểu, Lưỡng Thủy động, Vô danh động, Băng Hà động, Thanh Khê động, Trường Bạch sơn Cước ",
			"<#>Sa mạc sơn động tầng 1, 2, 3, và Dược Vương động tầng 4, Cán Viên động, Trường Bạch sơn Nam Lộc, Trường Bạch sơn Bắc Lộc "}

function map_help()
	ser = GetSeries() + 1
	lvl = floor(GetLevel()/10 + 1)
	if (lvl > 10) then lvl = 10 end
	if (ser == 1) then
		Say(npc_name.."<#>: Đối với hệ <color=red>Kim  "..lv_str[lvl].."<#><color>Đối với ngươi mà nói , nơi luyện công tốt nhất gồm có"..map0[lvl].."<#>. ",0)
	elseif (ser == 2) then
		Say(npc_name.."<#>: Đối với hệ <color=red>Mộc  "..lv_str[lvl].."<#><color>Đối với ngươi mà nói , nơi luyện công tốt nhất gồm có"..map1[lvl].."<#>. ",0)
	elseif (ser == 3) then
		Say(npc_name.."<#>: Đối với hệ <color=red>Thủy  "..lv_str[lvl].."<#><color>Đối với ngươi mà nói , nơi luyện công tốt nhất gồm có"..map2[lvl].."<#>. ",0)
	elseif (ser == 4) then
		Say(npc_name.."<#>: Đối với hệ <color=red>Hỏa  "..lv_str[lvl].."<#><color>Đối với ngươi mà nói , nơi luyện công tốt nhất gồm có"..map3[lvl].."<#>. ",0)
	else
		Say(npc_name.."<#>: Đối với hệ <color=red>Thổ  "..lv_str[lvl].."<#><color>Đối với ngươi mà nói , nơi luyện công tốt nhất gồm có"..map4[lvl].."<#>. ",0)
	end
end

function skill_help()
	fact_num = GetLastFactionNumber() + 1
	if (fact_num == 1) then				-- 少林
		Talk(5,"","Những người theo <color=red>Thiếu Lâm phái<color>, võ nghệ phân theo 3 hướng:","Hướng thứ nhất gọi là: 'Quyền Thiếu Lâm', lấy Hàng Long Bất Vũ, Thiếu Lâm Quyền Pháp, La Hán Trận, Long Trảo Hổ Trảo, Như Lai Thiên Diệp, Đạt Ma Độ Gianglàm chủ.","Hướng thứ hai gọi là: 'Côn Thiếu Lâm', lấy Kim Cang Phục Ma, Thiếu Lâm Côn pháp, La Hán Trận, Hoành Tảo Lục Hợp, Như Lai Thiên Diệp, Hoành Tảo Thiên Quân làm chủ.","Hướng thứ ba gọi là: 'Đao Thiếu Lâm', lấy Kim Cang Phục Ma, Thiếu Lâm Đao pháp, La Hán Trận, Ma Ha Vô Lượng, Như Lai Thiên Diệp, Vô Tướng Trảm làm chủ.","Ngoài ra còn có Bất Động Minh Vương, Sư Tử Hống, Dịch Cân kinh các loại võ công này giúp ích cho ngươi rất nhiều phương diện.")
	elseif (fact_num == 2) then		-- 天王
		Talk(5,"","Những người theo <color=red>Thiên Vương bang<color>, võ nghệ phân theo 3 hướng:","Hướng thứ nhất gọi là: 'Đao Thiên Vương', lấy Kinh Lôi Trảm, Thiên Vương  Đao pháp, Bát Phong Trảm, Vô Tâm Trảm, Thiên Vương Chiến ý, Phá Thiên Trảm làm chủ.","Hướng thứ hai gọi là: 'Thương Thiên Vương', lấy Hồi Phong Lạc Nhạn, Thiên Vương Thương pháp, Dương Quan Tam Điệp, Huyết Chiến Bát Phương, Thiên Vương Chiến ý, Truy Tinh Trục Nguyệt làm chủ.","Hướng thứ ba gọi là: 'Chùy Thiên Vương', lấy Trảm Long quyết, Thiên Vương Chùy Pháp, Hàng Vân Quyết, Thừa Long Quyết, Thiên Vương Chiến ý, Truy Phong Quyết làm chủ.","Ngoài ra còn có Tĩnh Tâm Quyết, Đoạn Hồn Thích, Kim Chung Tráo các loại võ công này giúp ích cho ngươi rất nhiều phương diện.")
	elseif (fact_num == 3) then		-- 唐门
		Talk(5,"","Những người theo <color=red> đường Môn <color> võ nghệ phân theo 4 hướng:","Hướng thứ nhất gọi là: 'Phi ĐaoĐường', lấy Tích Lịch Đơn, Đường Môn ám khí, Truy Tâm Tiễn, Tiểu Lý Phi Đao, Tâm Nhãn, Nhiếp Hồn Nguyệt ảnh làm chủ.","Hướng thứ hai gọi là: 'Tụ Tiễn Đường', lấy Tích Lịch Đơn, Đường Môn ám khí, Mạn Thiên Hoa Vũ, Thiên La Địa Võng, Tâm Nhãn, Bạo Vũ Lê Hoa làm chủ.","Hướng thứ ba gọi là: 'Phi TiêuĐường', lấy Tích Lịch Đơn, Đường Môn ám khí, Đoạt Hồn Tiêu, Tán Hoa Tiêu, Tâm Nhãn, Cửu Cung Phi Tinh làm chủ.","Hướng thứ tư gọi là: 'Hãm Tĩnh Đường', lấy Địa Diệm Hỏa, Độc Thích Cốt, Xuyên Tâm Thích, Hàn Băng Thích, Lôi Kích Thuật, Loạn Hoàn Kích làm chủ.")
	elseif (fact_num == 4) then		-- 五毒
		Talk(5,"","Những người theo <color=red>Ngũ Độc giáo<color>, võ nghệ phân theo 3 hướng:","Hướng thứ nhất gọi là: 'Chưởng Độc', lấy Độc Sa Chưởng, Ngũ Độc Chưởng Pháp, U Minh Khô Lâu, Thiên Cương Địa Sát, Ngũ Độc Kỳ Kinh, Âm Phong Thực Cốt làm chủ.","Hướng thứ hai gọi là: 'Đao độc', lấy Huyết Đao Độc Sát, Ngũ Độc Đao pháp, Bách Độc Xuyên Tâm, Chu Cáp Thanh Minh, Ngũ Độc Kỳ Kinh, Huyền Âm Trảm làm chủ.","Hướng thứ ba gọi là: 'Chú thuật độc', lấy Cửu Thiên Cuồng Lôi, Xích Diệm Thực Thiên, Băng Lam Huyền Tinh, Xuyên Y Phá Giáp, Xuyên Tâm Độc Thích, Đoạn Cân Hủ Cốt làm chủ.","Ngoài ra còn có Tạp Nan Dược Kinh, Vô Hình Độc, Vạn Độc Thực Tâm các loại võ công này giúp ích cho ngươi rất nhiều phương diện.")
	elseif (fact_num == 5) then		-- 峨嵋
		Talk(4,"","Những người theo <color=red>Nga Mi phái<color>, võ nghệ phân theo 3 hướng:","Hướng thứ nhất gọi là: 'Kiếm Tông Nga Mi', lấy Nhất Diệp Tri Thu, Nga Mi Kiếm pháp, Thôi Song Vọng Nguyệt, Bất Diệt Bất Tuyệt, Phật Pháp Vô Biên, Tam Nga Tề Tuyết làm chủ.","Hướng thứ hai gọi là: 'Khí Tông Nga Mi', lấy Phiêu Tuyết Xuyên Vân, Nga Mi Chưởng pháp, Tứ Tượng Đồng Quy, Phật Quang Phổ Chiếu, Phật Pháp Vô Biên, Phong Sương Toái ảnh làm chủ.","Hướng thứ ba hai gọi là: 'Toàn Phụ Nga Mi', lấy Từ Hàng Phổ Độ, Mộng Điệp, Lưu Thủy, Phật Tâm Từ Hữu, Thanh Âm Phạn Xướng, Phổ Độ Chúng Sinh làm chủ.")
	elseif (fact_num == 6) then		-- 翠烟
		Talk(4,"","Những người theo <color=red>Thúy Yên môn <color>, võ nghệ phân theo 2 hướng:","Hướng thứ nhất gọi là: 'Đơn đaoThúy Yên', lấy Phong Hoa Tuyết Nguyệt, Thúy Yên Đao pháp, Vũ Đả Lê Hoa, Mục Dã Lưu Tinh, Băng Cốt Tuyết Tâm, Băng Tung Vô ảnh làm chủ.","Hướng thứ hai gọi là: 'Song đaoThúy Yên', lấy Phong Quyển Tàn Tuyết, Thúy Yên Song đao, Phù Vân Tán Tuyết, Bích Hải Triều Sinh, Băng Cốt Tuyết Tâm, Băng Tâm Tiên Tử  làm chủ.","Ngoài ra còn có Băng Tâm Trái ảnh, Hộ Thể Hàn Băng, Tuyết ảnh các loại võ công này giúp ích cho ngươi rất nhiều phương diện")
	elseif (fact_num == 7) then		-- 丐帮
		Talk(4,"","Những người theo <color=red>Cái Bang <color>, võ nghệ phân theo 2 hướng:","Hướng thứ nhất gọi là: 'Chưởng Cái', lấy Kiến Nhân Thần Thủ, Cái Bang Chưởng Pháp, Giáng Long Chưởng, Kháng Long Hữu Hối, Túy Điệp Cuồng Vũ, Phi Long Tại Thiên làm chủ.","Hướng thứ hai gọi là: 'Côn Cái', lấy Diên Môn Thác Bát, Cái Bang Bổng pháp, Đả Cẩu Bổng, Bổng Đả ác Cẩu, Túy Điệp Cuồng Vũ, Thiên Hạ Vô Cẩu làm chủ.","Ngoài ra còn có Hóa Hiểm Vi Di, Hoạt Bất Lưu Thủ, Tiêu Diêu Công  các loại võ công này giúp ích cho ngươi rất nhiều phương diện")
	elseif (fact_num == 8) then		-- 天忍
		Talk(4,"","Những người theo <color=red>Thiên Nhẫn giáo<color>, võ nghệ phân theo 3 hướng:","Hướng thứ nhất gọi là: 'Chiến Nhẫn', lấy Tàn Dương Như Huyết, Thiên Nhẫn Mâu pháp, Liệt Hỏa Tình Thiên, Thâu Thiên Hoán Nhật, Thiên Ma Giải Thể,Vân Long Kích làm chủ.","Hướng thứ hai gọi là: 'Ma Nhẫn', lấy Đơn Chỉ Liệt Diệm, Thiên Nhẫn Đao pháp, Thôi Sơn Điền Hải, Ma Diệm Thất Sát, Thiên Ma Giải Thể, Thiên Ngoại Lưu Tinh làm chủ.","Hướng thứ ba gọi là: 'Chú thuật nhẫn', lấy Hỏa Liên Phần Hoa, ảo ảnh Phi Hồ, Phi Hồng Vô Tích, Bi Tô Thanh Phong, Lịch Ma Đoạt Hồn, Nhiếp Hồn Loạn Tâm làm chủ.")
	elseif (fact_num == 9) then		-- 武当
		Talk(4,"","Những người theo <color=red>Võ Đang phái<color>, võ nghệ phân theo 2 hướng:","Hướng thứ nhất gọi là: 'Khí Tông Võ Đang', lấy Nộ Lôi Chỉ, Võ Đang Quyền Pháp, Bác Cấp Nhi Phục, Vô Ngã Vô Kiếm, Thái Cực Thần Công, Thiên Địa Vô Cực làm chủ.","Hướng thứ hai gọi là: 'Kiếm Tông Võ Đang', lấy Thương Hải Minh Nguyệt, Võ Đang Kiếm pháp, Kiếm Phi Kinh Thiên, Tam Hoàn Thao Nguyệt, Thái Cực Thần Công, Nhân Kiếm Hợp Nhất  làm chủ.","Ngoài ra còn có Thất Tinh Trận, Thế Vân Tung, Tọa Vọng Vô Ngã các loại võ công này giúp ích cho ngươi rất nhiều phương diện")
	elseif (fact_num == 10) then		-- 昆仑
		Talk(5,"","Những người theo <color=red>Côn Lôn phái<color>, võ nghệ phân theo 3 hướng:","Hướng thứ nhất gọi là: 'Đao Côn Lôn', lấy Hô Phong Pháp, Côn Lôn Đao pháp, Nhất Khí Tam Thanh, Cuồng Phong Sậu Điện, Sương Ngạo Côn Lôn, Ngạo Tuyết Tiêu Phong làm chủ.","Hướng thứ hai gọi là: 'Kiếm Côn Lôn', lấy Cuồng Lôi Chấn Địa, Côn Lôn Kiếm pháp, Thiên Tế Tấn Lôi, Ngũ Lôi chính Pháp, Sương Ngạo Côn Lôn, Lôi Động Cửu Thiên làm chủ.","Hướng thứ ba gọi là: 'Chú thuật Côn Lôn', lấy Thúc Phược Chú, Ki Bán phù, Bắc Minh Đáo Hải, Khi Hàn Ngạo Tuyết, Mê Tung ảo ảnh, Túy Tiên Tá Cốt làm chủ.","Ngoài ra còn có Thanh Phong phù, Thiên Thanh Địa Trọc, Khí Tâm Phù các loại võ công này giúp ích cho ngươi rất nhiều phương diện")
	else									-- 白名
		Say(npc_name.."<#>: ngươi thậm chí chưa hề tham gia môn phái nào, nói gì đến chuyện luyện hay không luyện pháp ",0)
	end
end

GV_TSK_CD_OPEN = 35
tbDEFENCE_SIGNMAP = { 518, 519 }
tbSIGNMAP_POS = {
					{ 1582,3174 },
					{ 1588,3160 },
					{ 1604,3147 },
				}
tbDEFENCE_RETURN = {
						[1] = { 1520,3228, "Phượng Tường Phủ ", 2 },	--凤翔
						[11] = { 3018,5089, "Thành Đô Phủ ", 1 },	--成都
						[37] = { 1632,3185, "Biện Kinh Phủ ", 2 },	--汴京
						[78] = { 1439,3214, "Tương Dương Phủ ", 1 },	--襄阳
						[80] = { 1593,3197, "Dương Châu Phủ ", 1 },	--扬州
						[162] = { 1470,3269, "Đại Lý", 1 },	--大理
						[176] = { 1392,3313, "Lâm An Phủ ", 1 },	--临安
					}
CD_LEVEL_LIMIT = 80		--最低参加守城等级

function main(sel)
	
	local nNpcIndex = GetLastDiagNpc();
	local szNpcName = GetNpcName(nNpcIndex)
	if NpcName2Replace then
		szNpcName = NpcName2Replace(szNpcName)
	end
    Msg2Player(szNpcName)
	local tbDailog = DailogClass:new(szNpcName)
	EventSys:GetType("AddNpcOption"):OnEvent(szNpcName, tbDailog, nNpcIndex)
	G_ACTIVITY:OnMessage("ClickNpc", tbDailog, nNpcIndex)
	--弹出对话框
	
	tbDailog.szTitleMsg = npc_name.."<#>Tuy không phải là người trong giang hồ, nhưng hàng ngày ta thấy các ngươi qua lại rất nhiều lần. Không phải khoác lác vì hoàn cảnh các ngươi ta hiểu rất rõ. "
	
	local mapid = SubWorldIdx2ID( SubWorld )
	local camp = tbDEFENCE_RETURN[mapid][4]
						
	tbDailog:AddOptEntry("Tham gia Phong Vân Luận Kiếm", CallRescrptFunc )
	tbDailog:AddOptEntry("Tìm hiểu khu vực luyện công", map_help )
	tbDailog:AddOptEntry("Tìm hiểu võ nghệ bổn môn", skill_help )
	tbDailog:AddOptEntry("Tán gẫu", default_talk )
	tbDailog:AddOptEntry("Rời khỏi")
	
	if ( GetGlbValue( GV_TSK_CD_OPEN ) == camp ) then
		tbDailog:AddOptEntry("Tham gia chiến dịch thủ thành", want2cd_signmap)
	end
	
	
	tbDailog:Show()
end

function want2cd_signmap()
	if ( GetLevel() < CD_LEVEL_LIMIT ) then
		Say(npc_name..": á? Ngươi cũng muốn tham gia chiến dịch thủ thành àh? Đẳng cấp chưa đủ đâu"..CD_LEVEL_LIMIT.."Cấp, tài nghệ như ngươi đây giúp không được gì đâu, có thể mất mạng như chơi nữa, thôi ở lại thành này đi!", 0)
		return
	end
	Say(npc_name..": Ngươi muốn đi giữ thành àh? Muốn lắm àh? úi! Ngươi vĩ đại thật đó! Nhưng nghe đâu tình huống cấp bách lắm thì phải! Trong thành chỉ còn thủ được 2 tiếng nữa thôi, nếu trong 2 tiếng không kích lui được quân địch thì thất thủ rồi! Còn muốn tham gia chỉ có tướng quân mới quyết định được, ta có thể dẫn ngươi qua đó.", 2, "Ta biết rồi! Mau dẫn ta qua đó đi!/sure2cd_signmap", "Để ta chuẩn bị đã!/no")
end

function sure2cd_signmap()
	LeaveTeam();
	local mapid = SubWorldIdx2ID( SubWorld )
	local camp = tbDEFENCE_RETURN[mapid][4]
	if ( camp == nil ) then
		Say(npc_name..": Phía trước hình như không thông!", 0)
		return
	end
	if (camp == 1) then
		Msg2Player("Vào khu vực thủ thành phe Tống")
	else
		Msg2Player("Vào khu vực thủ thành phe Kim")
	end
	SetTask(TASKID_FIRE_ADDR, SubWorldIdx2ID(SubWorld))
	SetFightState(0)
	NewWorld(bt_getsignpos(camp))	--camp在守城卫兵处定义
end

function bt_getsignpos(camp)
	if ( camp ~= 1 and camp ~= 2 ) then
		camp = 1;
	end;
	local a = random(getn(tbSIGNMAP_POS))
	
	return tbDEFENCE_SIGNMAP[camp], tbSIGNMAP_POS[a][1], tbSIGNMAP_POS[a][2]
end

function cd_about_compose()
	Say(npc_name..": Haha! Nhìn trang bị của ngươi như vậy mà cũng đòi đi công thủ thành! Thôi nào! Đưa đây ta vá lại hộ cho!", 0)
end

function CallRescrptFunc()
	if ( GetLevel() < 40 ) then
		Talk( 1, "", npc_name..": Phong Vân Luận Kiếm là nơi rất nguy hiểm, chưa đạt cấp 40 không thể tham gia chiến trường." );
	else
		Say ( npc_name..": Nhân số đông sẽ chiếm ưu thế, tuy nhiên điểm số nhận được sẽ ít hơn, ngươi muốn đến nơi báo danh bên nào?", 3, "Vào điểm báo danh phe Vàng (T)/#DoRescriptFunc(1)", "Vào điểm báo danh phe Tím (K)/#DoRescriptFunc(2)","Để ta suy nghĩ lại./no" );
	end;
end;

function DoRescriptFunc(nSel)
	local tbsongjin_pos = {1608,3254};	--宋方坐标点
	local szstr = "Tống";
	if (nSel == 2) then
		tbsongjin_pos = {1566,3277};
		szstr = "Kim";
	end;
	if ( GetLevel() >= 40 and GetLevel() < 60 ) then
		NewWorld( 162, tbsongjin_pos[1], tbsongjin_pos[2]);
		SetFightState(0);
		DisabledUseTownP(0); -- 不限制其使用回城符
		Msg2Player( "Đã vào điểm báo danh" );
	elseif ( GetLevel() >= 60 and GetLevel() < 90 ) then
		NewWorld( 162, tbsongjin_pos[1], tbsongjin_pos[2]);
		SetFightState(0);
		DisabledUseTownP(0); -- 不限制其使用回城符
		Msg2Player( "Đã vào điểm báo danh" );
	else
		NewWorld( 162, tbsongjin_pos[1], tbsongjin_pos[2]);
		SetFightState(0);
		DisabledUseTownP(0); -- 不限制其使用回城符
		Msg2Player( "Đã vào điểm báo danh" );
	end
end;

function no()
end